import type { AiProposal } from "../../ipc";

type ReviewInput = Pick<AiProposal, "findings" | "settings" | "new_objects" | "modified" | "removed">;

/** Keep a missing check distinct from a passed check. Preserve source order within each status. */
export function proposalReview(proposal: ReviewInput) {
  const findings = proposal.findings ?? [];
  const failed = findings.filter(f => f.status === "failed");
  const open = findings.filter(f => f.status !== "failed" && f.status !== "verified");
  const verified = findings.filter(f => f.status === "verified");
  const summary = [
    failed.length && failed.length + " fehlerhaft",
    open.length && open.length + " ungeprüft",
    verified.length && verified.length + " geprüft",
  ].filter(Boolean).join(" · ");
  const settings = proposal.settings ?? [];
  return {
    settings,
    drawing: !settings.length || proposal.new_objects + proposal.removed + proposal.modified > 0,
    findings: [...failed, ...open, ...verified],
    summary,
    attention: !!(failed.length || open.length),
  };
}

/** Keep spoken decisions and the voice controls in sync with the visible review. */
export function needsProposalReview(proposal: Pick<AiProposal, "revision" | "settings" | "findings">, blocked: string | null) {
  return blocked === proposal.revision || !!proposal.settings?.length || !!proposal.findings?.some(f => f.status !== "verified");
}
