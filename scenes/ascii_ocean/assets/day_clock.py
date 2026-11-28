#!/usr/bin/env python3
"""Emit local day phase. Set TEST_DAY_SECONDS > 0 to accelerate a full day."""
import os
import time
from datetime import datetime

# Edit these defaults or override with environment variables.
TEST_DAY_SECONDS = 0.0  # 0 = actual local time; 120 = full day in two minutes
TEST_START_HOUR = 8.0
cycle = float(os.environ.get("FLOATPAPER_DAY_TEST_SECONDS", TEST_DAY_SECONDS))
if cycle < 0:
    raise ValueError("test day length must be nonnegative")
if cycle:
    # Explicit epoch makes separate polling subprocesses share one clock.
    epoch = float(os.environ.get("FLOATPAPER_DAY_TEST_EPOCH", "0"))
    start = float(os.environ.get("FLOATPAPER_DAY_START_HOUR", TEST_START_HOUR))
    phase = ((time.time() - epoch) / cycle + start / 24.0) % 1.0
else:
    now = datetime.now()
    phase = (now.hour * 3600 + now.minute * 60 + now.second + now.microsecond / 1e6) / 86400.0
print(f"{phase:.9f}")
