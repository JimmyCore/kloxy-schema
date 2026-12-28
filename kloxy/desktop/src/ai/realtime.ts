// Realtime voice uses WebRTC for audio and the desktop dispatcher for tools and conversation history.

import { dispatch, voice } from "./ipc_chat";
import { setInputLevel, setOutputProbe, type Levels } from "./voiceLevel";
import { attachFx } from "./speech";

export type TalkState = "connecting" | "listen" | "hear" | "think" | "speak";

export interface TalkEvents {
  state: (s: TalkState) => void;
  heard: (text: string) => void;
  saying: (text: string) => void;
  failed: (msg: string, closed: boolean) => void;
}

interface Ev {
  type: string;
  [k: string]: unknown;
}

function probeOf(a: AnalyserNode): () => Levels {
  const time = new Float32Array(a.fftSize);
  const freq = new Uint8Array(a.frequencyBinCount);
  return () => {
    a.getFloatTimeDomainData(time);
    let sum = 0;
    for (const v of time) sum += v * v;
    const rms = Math.sqrt(sum / time.length);
    const level = rms <= 1e-5 ? 0 : Math.min(Math.max((20 * Math.log10(rms) + 50) / 50, 0), 1);
    a.getByteFrequencyData(freq);
    const split = Math.floor((3000 / (a.context.sampleRate / 2)) * freq.length);
    let lo = 0;
    let hi = 0;
    for (let i = 1; i < freq.length; i++) (i < split ? (lo += freq[i]) : (hi += freq[i]));
    return { level, high: lo + hi > 0 ? Math.min((hi / (lo + hi)) * 2.5, 1) : 0 };
  };
}

export class Talk {
  private pc: RTCPeerConnection | null = null;
  private dc: RTCDataChannel | null = null;
  private mic: MediaStream | null = null;
  private ctx: AudioContext | null = null;
  private out = new Audio();
  private micTimer = 0;
  private closed = false;
  // Queue notifications until response.done.
  private responding = false;
  private waiting: string[] = [];
  private calls: Promise<void>[] = [];
  private said = "";
  private state: TalkState = "connecting";

  constructor(
    private ev: TalkEvents,
    private fx = "",
  ) {}

  private set(s: TalkState) {
    if (this.state === s) return;
    this.state = s;
    this.ev.state(s);
  }

  private send(e: object) {
    if (this.dc?.readyState === "open") this.dc.send(JSON.stringify(e));
  }

  async start(): Promise<void> {
    this.set("connecting");
    try {
      this.mic = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
    } catch (e) {
      throw new Error(`Kein Zugriff aufs Mikrofon: ${String(e)}`);
    }
    if (this.closed) {
      // A late permission grant belongs to this stream only. A new call may already be live.
      this.mic.getTracks().forEach(t => t.stop());
      this.mic = null;
      return;
    }
    this.ctx = new AudioContext();
    // Microphone level for the voice indicator.
    const micA = this.ctx.createAnalyser();
    micA.fftSize = 1024;
    this.ctx.createMediaStreamSource(this.mic).connect(micA);
    const micProbe = probeOf(micA);
    this.micTimer = window.setInterval(() => setInputLevel(micProbe().level), 50);

    const pc = new RTCPeerConnection();
    this.pc = pc;
    this.out.autoplay = true;
    pc.ontrack = (e) => {
      if (this.closed) return;
      const stream = e.streams[0];
      // Chromium needs an attached audio element even when the effects chain provides the output.
      this.out.srcObject = stream;
      this.out.muted = !!this.fx;
      void this.out.play().catch(() => undefined);
      if (this.ctx) {
        void this.ctx.resume().catch(() => undefined);
        const src = this.ctx.createMediaStreamSource(stream);
        let a: AnalyserNode;
        if (this.fx) a = attachFx(this.ctx, src, this.fx);
        else {
          a = this.ctx.createAnalyser();
          a.fftSize = 1024;
          a.smoothingTimeConstant = 0.55;
          src.connect(a);
        }
        setOutputProbe(probeOf(a));
      }
    };
    pc.onconnectionstatechange = () => {
      if (!this.closed && (pc.connectionState === "failed" || pc.connectionState === "disconnected")) this.fail("Die Verbindung ist abgebrochen.");
    };
    for (const t of this.mic.getTracks()) pc.addTrack(t, this.mic);
    const dc = pc.createDataChannel("oai-events");
    this.dc = dc;
    dc.onmessage = (m) => {
      try {
        this.onEvent(JSON.parse(String(m.data)) as Ev);
      } catch {
        // Ignore malformed messages.
      }
    };
    dc.onopen = () => { if (!this.closed) this.set("listen"); };
    const offer = await pc.createOffer();
    if (this.closed) return;
    await pc.setLocalDescription(offer);
    if (this.closed) return;
    const answer = await voice.realtime(offer.sdp ?? "");
    if (this.closed) return;
    await pc.setRemoteDescription({ type: "answer", sdp: answer });
    if (!this.closed) void dispatch.live(true).catch(() => undefined);
  }

  // Announce new task notifications.
  note(text: string) {
    if (this.responding || this.state === "hear") {
      this.waiting.push(text);
      return;
    }
    this.send({ type: "conversation.item.create", item: { type: "message", role: "user", content: [{ type: "input_text", text }] } });
    this.send({ type: "response.create" });
  }

  // Stop playback without closing the microphone.
  interrupt() {
    this.send({ type: "response.cancel" });
    this.send({ type: "output_audio_buffer.clear" });
    this.set("listen");
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    this.cleanup();
  }

  private fail(msg: string) {
    if (this.closed) return;
    this.closed = true;
    this.cleanup();
    this.ev.failed(msg, true);
  }

  private cleanup() {
    window.clearInterval(this.micTimer);
    try {
      this.dc?.close();
      this.pc?.getSenders().forEach((s) => s.track?.stop());
      this.pc?.close();
    } catch {
      // Already closed.
    }
    this.mic?.getTracks().forEach((t) => t.stop());
    this.out.srcObject = null;
    void this.ctx?.close().catch(() => undefined);
    this.pc = null;
    this.dc = null;
    this.mic = null;
    this.ctx = null;
    setOutputProbe(null);
    setInputLevel(0);
    void dispatch.live(false).catch(() => undefined);
  }

  private flushNotes() {
    if (this.responding || this.waiting.length === 0) return;
    const all = this.waiting.splice(0).join("\n");
    this.note(all);
  }

  private onEvent(e: Ev) {
    if (this.closed) return;
    switch (e.type) {
      case "input_audio_buffer.speech_started":
        this.set("hear");
        break;
      case "input_audio_buffer.speech_stopped":
        this.set("think");
        break;
      case "conversation.item.input_audio_transcription.completed": {
        const t = String(e.transcript ?? "").trim();
        if (t) {
          this.ev.heard(t);
          void dispatch.log(true, t).catch(() => undefined);
        }
        break;
      }
      case "response.created":
        this.responding = true;
        this.said = "";
        break;
      case "response.output_audio_transcript.delta":
      case "response.audio_transcript.delta":
        this.said += String(e.delta ?? "");
        this.ev.saying(this.said);
        break;
      case "response.output_audio_transcript.done":
      case "response.audio_transcript.done": {
        const t = String(e.transcript ?? this.said).trim();
        this.ev.saying(t);
        if (t) void dispatch.log(false, t).catch(() => undefined);
        break;
      }
      case "output_audio_buffer.started":
        this.set("speak");
        break;
      case "output_audio_buffer.stopped":
      case "output_audio_buffer.cleared":
        if (this.state === "speak") this.set("listen");
        break;
      case "response.function_call_arguments.done": {
        const name = String(e.name ?? "");
        const callId = String(e.call_id ?? "");
        let input: unknown = {};
        try {
          input = JSON.parse(String(e.arguments ?? "{}"));
        } catch {
          input = {};
        }
        this.set("think");
        this.calls.push(
          dispatch
            .call(name, input)
            .catch((err) => JSON.stringify({ error: String(err) }))
            .then((output) => this.send({ type: "conversation.item.create", item: { type: "function_call_output", call_id: callId, output } })),
        );
        break;
      }
      case "response.done": {
        this.responding = false;
        const calls = this.calls.splice(0);
        if (calls.length) {
          // Request the next reply once all tool calls have finished.
          void Promise.all(calls).then(() => this.send({ type: "response.create" }));
          this.responding = true;
        } else {
          if (this.state === "think") this.set("listen");
          this.flushNotes();
        }
        break;
      }
      case "error": {
        const err = e.error as { message?: string; code?: string } | undefined;
        // The response may already have ended by the time cancellation arrives.
        if (err?.code === "response_cancel_not_active") break;
        this.ev.failed(err?.message ?? "Fehler im Echtzeit-Gespräch.", false);
        break;
      }
    }
  }
}
