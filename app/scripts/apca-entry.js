// The APCA rules for the accessibility check (scripts/a11y.mjs), bundled for the page under test.
// Never imported by the app: apca-w3 and colorparsley are licensed for testing web content, not
// for shipping in the app (see docs/stage-2/STAGE-2.md, S10).
import registerAPCACheck from "apca-check";

// Bronze, APCA's minimum, is the gate. Silver+ (by size and weight) is reported as the target.
registerAPCACheck("bronze");
registerAPCACheck("silver");
