# ICCR-III Round 28 — Robot Alternative Usability Validation

Baseline `891c09a1`. Pre-registered acceptance:
- tasks with robot_alternatives require at least one usable alternative (Available, health >= min_health);
- strict runner performs this check in addition to group occupancy;
- regression added; viability lib and clippy green.
