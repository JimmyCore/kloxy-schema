import assert from "node:assert/strict";
import { test } from "node:test";
import { needsProposalReview, proposalReview } from "../src/ai/chat/proposalReview.ts";

const base = { settings: [], new_objects: 0, modified: 0, removed: 0 };
const finding = (reference: string, status: "verified" | "failed" | "unverified") =>
  ({ reference, status, objects: [], reasons: [], action: "", expected: null, observed: null });

test("show failed and missing evidence first without mutating the snapshot", () => {
  const findings = [finding("A", "verified"), finding("B", "unverified"), finding("C", "failed"), finding("D", "failed")];
  const result = proposalReview({ ...base, findings });
  assert.equal(result.attention, true);
  assert.equal(result.summary, "2 fehlerhaft · 1 ungeprüft · 1 geprüft");
  assert.deepEqual(result.findings.map(f => f.reference), ["C", "D", "B", "A"]);
  assert.equal(findings[0].reference, "A");
});

test("no evidence does not claim a pass and missing evidence stays visible", () => {
  assert.equal(proposalReview(base).summary, "");
  assert.equal(proposalReview({ ...base, findings: [finding("B", "unverified")] }).attention, true);
  assert.equal(proposalReview({ ...base, findings: [finding("A", "verified")] }).attention, false);
});

test("only settings-only proposals omit sheet navigation", () => {
  const settings = [{ key: "H01", previous: false, value: true }];
  assert.equal(proposalReview({ ...base, settings }).drawing, false);
  assert.equal(proposalReview({ ...base, settings, removed: 1 }).drawing, true);
  assert.equal(proposalReview(base).drawing, true);
});

test("voice acceptance redirects to the chat for settings, unresolved evidence and blocked revisions", () => {
  const proposal = { revision: "v2", settings: [], findings: [finding("A", "verified")] };
  assert.equal(needsProposalReview(proposal, "v1"), false);
  assert.equal(needsProposalReview(proposal, "v2"), true);
  assert.equal(needsProposalReview({ ...proposal, settings: [{ key: "H01", previous: false, value: true }] }, null), true);
  for (const state of ["failed", "unverified"] as const) {
    assert.equal(needsProposalReview({ ...proposal, findings: [finding("B", state)] }, null), true);
  }
});
