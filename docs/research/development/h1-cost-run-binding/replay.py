"""Replay the corrected independent H1 meter run binding."""

import importlib.util
import sys
from pathlib import Path


path = Path("docs/research/development/h1-authenticated-costs/probe.py")
spec = importlib.util.spec_from_file_location("physical_fixture", path)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
old_format = sys.argv[-1] == "--old-format"
if old_format:
    sys.argv.pop()
fixture.main(meter_version=1 if old_format else 2, check_run_binding=True)
