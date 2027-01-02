// The one review pattern (the briefs' Y-09): one layout and one pair of words for every change an
// agent or the app proposes. Frozen after slice F7: later uses set verbs and calls through props.
export { ReviewLayout, ReviewOverline, type ReviewDecision, type ReviewFact, type ReviewLayoutProps, type ReviewVerb } from "./ReviewLayout";
export { FileDiffs, type ChangeRead } from "./FileDiffs";
export { RejectConfirm, REJECT_CHANGE, REJECT_FIX, type RejectWords } from "./RejectConfirm";
export { ProposalReview, useProposalCalls, reviewAddress, useFiledBy, type ProposalKind } from "./ProposalReview";
export * from "./model";
