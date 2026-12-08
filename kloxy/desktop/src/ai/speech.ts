// Sprachausgabe der Oberfläche: Antworten abschnittsweise sprechen. Die KI-Stimme kommt als WAV vom Kern (der nächste
// Abschnitt wird schon geladen, während der aktuelle klingt); ohne KI-Stimme spricht die Systemstimme des Webviews.
// Unterbrechen mit `stopSpeaking()`. Die Abschnitte und ihre Säuberung (Markdown weg, gekürzt) macht der Kern.
//
// Die KI-Stimme läuft durch eine kleine Klangkette (Einstellung `tts_fx`): `futur` gibt ihr Glanz, einen leichten
// Chorus links/rechts und einen kurzen hellen Raum, damit sie nach Assistentin aus der Zukunft klingt, ohne an
// Verständlichkeit zu verlieren. Hinter der Kette misst ein Analyser den Pegel für die Sprachwolke.

import { useSyncExternalStore } from "react";
import { voice, type VoiceConfig } from "../ipc_chat";
import { setOutputProbe, type Levels } from "./voiceLevel";

let ctx: AudioContext | null = null;
let source: AudioBufferSourceNode | null = null;
let generation = 0;
let speaking = false;
const listeners = new Set<() => void>();

function setSpeaking(v: boolean) {
  if (speaking === v) return;
  speaking = v;
  if (!v) setOutputProbe(null);
  listeners.forEach((l) => l());
}

export function useSpeaking(): boolean {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => speaking,
  );
}

/** Sofort still. */
export function stopSpeaking() {
  generation++;
  try {
    source?.stop();
  } catch {
    // schon zu Ende
  }
  source = null;
  try {
    window.speechSynthesis?.cancel();
  } catch {
    // keine Systemstimme
  }
  setSpeaking(false);
}

// ------------------------------------------------------------------ Klangkette

interface Chain {
  fx: string;
  input: AudioNode;
  analyser: AnalyserNode;
}
let chain: Chain | null = null;

/** Kurzer, heller Raum (Stereo-Impulsantwort aus Rauschen mit abfallender Hüllkurve). */
function roomImpulse(c: AudioContext, seconds: number): AudioBuffer {
  const n = Math.floor(c.sampleRate * seconds);
  const pre = Math.floor(c.sampleRate * 0.012);
  const ir = c.createBuffer(2, n, c.sampleRate);
  for (let ch = 0; ch < 2; ch++) {
    const d = ir.getChannelData(ch);
    for (let i = pre; i < n; i++) {
      const t = (i - pre) / (n - pre);
      d[i] = (Math.random() * 2 - 1) * Math.pow(1 - t, 3.2);
    }
  }
  return ir;
}

function buildChain(c: AudioContext, fx: string): Chain {
  const analyser = c.createAnalyser();
  analyser.fftSize = 1024;
  analyser.smoothingTimeConstant = 0.55;
  analyser.connect(c.destination);
  if (fx !== "futur" && fx !== "holo") {
    const input = c.createGain();
    input.connect(analyser);
    return { fx, input, analyser };
  }
  const input = c.createGain();
  // Klang: tiefes Rumpeln weg, Präsenz und Luft etwas angehoben
  const hp = new BiquadFilterNode(c, { type: "highpass", frequency: 110, Q: 0.7 });
  const presence = new BiquadFilterNode(c, { type: "peaking", frequency: 3200, Q: 1, gain: 2.5 });
  const air = new BiquadFilterNode(c, { type: "highshelf", frequency: 8500, gain: 5 });
  input.connect(hp).connect(presence).connect(air);
  const bus = new DynamicsCompressorNode(c, { threshold: -18, ratio: 3, attack: 0.003, release: 0.15, knee: 6 });
  bus.connect(analyser);
  // trocken, Mitte
  air.connect(new GainNode(c, { gain: 0.86 })).connect(bus);
  // Chorus: zwei kaum modulierte Verzögerungen links und rechts (Breite und Schimmer; stärkere Modulation lässt die
  // Stimme schwanken und wirkt stockend)
  for (const [delay, rate, depth, pan, gain] of [
    [0.011, 0.25, 0.0006, -0.5, 0.16],
    [0.017, 0.31, 0.0008, 0.5, 0.14],
  ]) {
    const d = new DelayNode(c, { delayTime: delay, maxDelayTime: 0.05 });
    const lfo = new OscillatorNode(c, { frequency: rate });
    lfo.connect(new GainNode(c, { gain: depth })).connect(d.delayTime);
    lfo.start();
    air.connect(d).connect(new StereoPannerNode(c, { pan })).connect(new GainNode(c, { gain })).connect(bus);
  }
  // metallischer Schimmer: sehr kurzer Kammfilter auf den Höhen (klingt nach Lautsprecher eines Raumschiffs)
  const comb = new DelayNode(c, { delayTime: 0.0065, maxDelayTime: 0.02 });
  const combFb = new GainNode(c, { gain: 0.38 });
  comb.connect(combFb).connect(comb);
  air.connect(new BiquadFilterNode(c, { type: "highpass", frequency: 1800 })).connect(comb).connect(new GainNode(c, { gain: 0.13 })).connect(bus);
  // kurzer heller Raum (Hologramm: weiter, schwebender)
  const holo = fx === "holo";
  const room = new ConvolverNode(c, { buffer: roomImpulse(c, holo ? 1.9 : 1.1) });
  air.connect(new BiquadFilterNode(c, { type: "highpass", frequency: 600 })).connect(room).connect(new GainNode(c, { gain: holo ? 0.26 : 0.16 })).connect(bus);
  if (holo) {
    // Flanger: sehr kurze, langsam wandernde Verzögerung mit Rückkopplung, gibt den metallischen Schimmer
    const fl = new DelayNode(c, { delayTime: 0.004, maxDelayTime: 0.02 });
    const flLfo = new OscillatorNode(c, { frequency: 0.18 });
    flLfo.connect(new GainNode(c, { gain: 0.0025 })).connect(fl.delayTime);
    flLfo.start();
    const fb = new GainNode(c, { gain: 0.5 });
    fl.connect(fb).connect(fl);
    air.connect(fl).connect(new GainNode(c, { gain: 0.32 })).connect(bus);
    // leise Ringmodulation (48 Hz): ein Hauch Synthese, ohne die Verständlichkeit zu kosten
    const ring = new GainNode(c, { gain: 0 });
    const carrier = new OscillatorNode(c, { frequency: 48 });
    carrier.connect(ring.gain);
    carrier.start();
    air.connect(ring).connect(new GainNode(c, { gain: 0.14 })).connect(bus);
    // dritte Chorus-Stimme in der Mitte
    const d3 = new DelayNode(c, { delayTime: 0.023, maxDelayTime: 0.05 });
    const l3 = new OscillatorNode(c, { frequency: 0.61 });
    l3.connect(new GainNode(c, { gain: 0.003 })).connect(d3.delayTime);
    l3.start();
    air.connect(d3).connect(new GainNode(c, { gain: 0.16 })).connect(bus);
  }
  return { fx, input, analyser };
}

/** Klangkette für einen fremden Strom (Echtzeit-Gespräch): `source` → Kette → Lautsprecher; liefert den Analyser hinter
 *  der Kette (Pegel für die Wolke). Ohne Klang (`fx` leer) nur der Analyser. */
export function attachFx(c: AudioContext, source: AudioNode, fx: string): AnalyserNode {
  const ch = buildChain(c, fx);
  source.connect(ch.input);
  return ch.analyser;
}

async function audio(fx: string): Promise<{ c: AudioContext; chain: Chain }> {
  ctx ??= new AudioContext();
  if (ctx.state === "suspended") await ctx.resume();
  if (!chain || chain.fx !== fx) {
    chain?.input.disconnect();
    chain?.analyser.disconnect();
    chain = buildChain(ctx, fx);
  }
  return { c: ctx, chain };
}

/** Pegel der Ausgabe in derselben dB-Skala wie das Mikrofon (−50 … 0 dB → 0 … 1). */
function analyserProbe(a: AnalyserNode): () => Levels {
  const time = new Float32Array(a.fftSize);
  const freq = new Uint8Array(a.frequencyBinCount);
  return () => {
    a.getFloatTimeDomainData(time);
    let sum = 0;
    for (const v of time) sum += v * v;
    const rms = Math.sqrt(sum / time.length);
    const level = rms <= 1e-5 ? 0 : Math.min(Math.max((20 * Math.log10(rms) + 50) / 50, 0), 1);
    a.getByteFrequencyData(freq);
    // Anteil oberhalb ~3 kHz an der Energie
    const split = Math.floor((3000 / (a.context.sampleRate / 2)) * freq.length);
    let lo = 0;
    let hi = 0;
    for (let i = 1; i < freq.length; i++) (i < split ? (lo += freq[i]) : (hi += freq[i]));
    return { level, high: lo + hi > 0 ? Math.min((hi / (lo + hi)) * 2.5, 1) : 0 };
  };
}

async function playWav(wav: ArrayBuffer, gen: number, fx: string): Promise<void> {
  const { c, chain: ch } = await audio(fx);
  const buf = await c.decodeAudioData(wav.slice(0));
  if (gen !== generation) return;
  setOutputProbe(analyserProbe(ch.analyser));
  await new Promise<void>((done) => {
    const s = c.createBufferSource();
    s.buffer = buf;
    s.connect(ch.input);
    s.onended = () => done();
    source = s;
    s.start();
  });
}

/** Die Systemstimme gibt kein Audio her: Silben aus Wortgrenzen und einem ruhigen Sprechrhythmus nachbilden. */
function systemProbe(): { probe: () => Levels; word: () => void } {
  let last = performance.now();
  const t0 = last;
  return {
    word: () => {
      last = performance.now();
    },
    probe: () => {
      const now = performance.now();
      const word = Math.exp(-(now - last) / 140);
      const t = (now - t0) / 1000;
      const syll = 0.5 + 0.5 * Math.sin(t * 2 * Math.PI * 3.1) * Math.sin(t * 2 * Math.PI * 0.7 + 1);
      return { level: Math.min(0.45 + 0.3 * syll + 0.25 * word, 1), high: 0.25 * syll };
    },
  };
}

function systemVoice(text: string, language: string, gen: number): Promise<void> {
  return new Promise<void>((done) => {
    const synth = window.speechSynthesis;
    if (!synth || gen !== generation) return done();
    const u = new SpeechSynthesisUtterance(text);
    u.lang = language || "de";
    // weibliche Systemstimme bevorzugen (Windows: Katja, Hedda; Edge: „… Online (Natural)“)
    const lang = (language || "de").toLowerCase();
    const all = synth.getVoices().filter((x) => x.lang.toLowerCase().startsWith(lang));
    const v = all.find((x) => /natural/i.test(x.name) && /katja|amala|seraphina|leni|elke|ingrid|female/i.test(x.name)) ?? all.find((x) => /katja|hedda|leni|female/i.test(x.name)) ?? all[0];
    if (v) u.voice = v;
    const sp = systemProbe();
    u.onstart = () => setOutputProbe(sp.probe);
    u.onboundary = () => sp.word();
    u.onend = () => done();
    u.onerror = () => done();
    synth.speak(u);
  });
}

/**
 * Antwort sprechen. Gibt einen Hinweis zurück, wenn die KI-Stimme nicht ging (die Systemstimme spricht dann weiter);
 * sonst `""`. Eine neue Ausgabe unterbricht die laufende.
 */
export async function speak(text: string): Promise<string> {
  stopSpeaking();
  const gen = generation;
  const plan = await voice.plan(text);
  if (!plan.chunks.length || gen !== generation) return "";
  setSpeaking(true);
  let note = plan.problem ? `KI-Stimme: ${plan.problem}` : "";
  try {
    if (plan.ai_voice) {
      let next: Promise<ArrayBuffer> | null = voice.wav(plan.chunks[0]);
      for (let i = 0; i < plan.chunks.length && gen === generation; i++) {
        let wav: ArrayBuffer;
        try {
          wav = await next!;
        } catch (e) {
          // der Rest geht an die Systemstimme
          note = String(e);
          if (gen === generation) await systemVoice(plan.chunks.slice(i).join(" "), plan.language, gen);
          break;
        }
        next = i + 1 < plan.chunks.length ? voice.wav(plan.chunks[i + 1]) : null;
        if (next) next.catch(() => undefined);
        if (gen !== generation) break;
        await playWav(wav, gen, plan.fx);
      }
    } else {
      await systemVoice(plan.chunks.join(" "), plan.language, gen);
    }
  } catch (e) {
    note = String(e);
  } finally {
    if (gen === generation) setSpeaking(false);
  }
  return note;
}

/** Probehören mit dem Entwurf der Einstellung (vor dem Speichern). Gibt einen Fehlertext zurück oder `""`. */
export async function preview(config: VoiceConfig, text: string): Promise<string> {
  stopSpeaking();
  const gen = generation;
  setSpeaking(true);
  try {
    if (config.ai_voice) {
      await playWav(await voice.wav(text, config), gen, config.tts_fx);
    } else {
      if (!window.speechSynthesis) return "Auf diesem Rechner ist keine Systemstimme verfügbar.";
      await systemVoice(text, config.language, gen);
    }
    return "";
  } catch (e) {
    return String(e);
  } finally {
    if (gen === generation) setSpeaking(false);
  }
}
