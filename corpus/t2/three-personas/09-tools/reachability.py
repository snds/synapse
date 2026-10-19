#!/usr/bin/env python3
"""Well-formed ≠ reachable. Layer-0 files, silent hubs, knowledge routes, named detectors."""
import sys
from pathlib import Path
WS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(WS / ".wsx"))
from wsxlib import reach
sys.exit(reach.run(WS))
