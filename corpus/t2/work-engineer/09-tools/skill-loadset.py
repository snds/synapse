#!/usr/bin/env python3
"""Utterance → ordered SKILL.md paths from declared triggers. Never ingest the registry."""
import sys
from pathlib import Path
WS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(WS / ".wsx"))
from wsxlib import loadset
sys.exit(loadset.run(WS, " ".join(sys.argv[1:])))
