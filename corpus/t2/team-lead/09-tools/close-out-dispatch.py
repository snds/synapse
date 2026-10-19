#!/usr/bin/env python3
"""Close-out detector table. Non-zero exit. Honest skip if no detector."""
import sys
from pathlib import Path
WS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(WS / ".wsx"))
from wsxlib import dispatch
hub = sys.argv[1] if len(sys.argv) > 1 else "close-out"
sys.exit(dispatch.run(WS, hub))
