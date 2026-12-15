#!/usr/bin/env python3
"""Tests for the re-run decision in rerun_infra.py.

Run with: python3 .github/scripts/test_rerun_infra.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import rerun_infra as ri  # noqa: E402


def step(name, conclusion="success", status="completed"):
    return {"name": name, "status": status, "conclusion": conclusion}


def job(name, conclusion, steps=(), status="completed"):
    return {"name": name, "status": status, "conclusion": conclusion, "steps": list(steps)}


def run(conclusion="failure", attempt=1, **extra):
    return {"id": 10, "conclusion": conclusion, "run_attempt": attempt,
            "head_branch": "main", "event": "push",
            "created_at": "2026-12-15T10:00:00Z", **extra}


NO_RUNNER = job("consumers (macos-15)", "cancelled", steps=[])
RAN_AND_FAILED = job("clippy", "failure", steps=[
    step("Set up job"), step("Run actions/checkout@v7"),
    step("Lint every crate", "failure"), step("Post checkout", "skipped", "completed"),
])
PASSED = job("rustdoc", "success", steps=[step("Set up job"), step("Build")])


class CompletedSteps(unittest.TestCase):
    def test_no_steps_means_never_ran(self):
        self.assertTrue(ri.never_ran(job("x", "cancelled", steps=[])))
        self.assertTrue(ri.never_ran({"name": "x", "conclusion": "failure", "steps": None}))
        self.assertTrue(ri.never_ran({"name": "x", "conclusion": "failure"}))

    def test_skipped_and_queued_steps_do_not_count(self):
        steps = [step("a", "skipped"), step("b", None, "queued"), step("c", None, "in_progress")]
        self.assertTrue(ri.never_ran(job("x", "cancelled", steps=steps)))

    def test_set_up_job_counts(self):
        self.assertFalse(ri.never_ran(job("x", "failure", steps=[step("Set up job")])))

    def test_cancelled_while_running_counts(self):
        steps = [step("Set up job"), step("Build", "cancelled")]
        self.assertEqual(ri.completed_steps(job("x", "cancelled", steps=steps)), 2)


class Decide(unittest.TestCase):
    def test_reruns_when_every_failed_job_never_ran(self):
        other = job("windows", "failure", steps=[])
        decision = ri.decide(run(), [PASSED, NO_RUNNER, other], newer_run_exists=False)
        self.assertTrue(decision.rerun, decision.reason)
        self.assertIn("consumers (macos-15)", decision.reason)

    def test_cancelled_run_is_retried(self):
        self.assertTrue(ri.decide(run("cancelled"), [NO_RUNNER], False).rerun)

    def test_never_reruns_a_real_failure(self):
        decision = ri.decide(run(), [PASSED, RAN_AND_FAILED], False)
        self.assertFalse(decision.rerun)
        self.assertIn("clippy", decision.reason)

    def test_one_real_failure_blocks_the_infra_retry(self):
        self.assertFalse(ri.decide(run(), [NO_RUNNER, RAN_AND_FAILED], False).rerun)

    def test_cancelled_after_running_is_not_infra(self):
        cancelled = job("fuzz", "cancelled", steps=[step("Set up job"), step("Fuzz", "cancelled")])
        self.assertFalse(ri.decide(run("cancelled"), [cancelled], False).rerun)

    def test_attempt_limit(self):
        self.assertTrue(ri.decide(run(attempt=2), [NO_RUNNER], False).rerun)
        self.assertFalse(ri.decide(run(attempt=3), [NO_RUNNER], False).rerun)
        self.assertFalse(ri.decide(run(attempt=4), [NO_RUNNER], False).rerun)

    def test_successful_or_skipped_runs_are_left_alone(self):
        for conclusion in ("success", "skipped", "neutral", None):
            self.assertFalse(ri.decide(run(conclusion), [NO_RUNNER], False).rerun, conclusion)

    def test_superseded_run_is_left_cancelled(self):
        self.assertFalse(ri.decide(run("cancelled"), [NO_RUNNER], newer_run_exists=True).rerun)

    def test_no_failed_jobs(self):
        skipped = job("deploy", "skipped", steps=[])
        self.assertFalse(ri.decide(run(), [PASSED, skipped], False).rerun)

    def test_skipped_dependents_do_not_block(self):
        skipped = job("publish", "skipped", steps=[])
        self.assertTrue(ri.decide(run(), [NO_RUNNER, skipped], False).rerun)

    def test_incomplete_jobs_block(self):
        pending = job("slow", None, steps=[], status="in_progress")
        self.assertFalse(ri.decide(run(), [NO_RUNNER, pending], False).rerun)


class NewerRun(unittest.TestCase):
    def test_later_run_on_same_branch_and_event(self):
        later = {"id": 11, "head_branch": "main", "event": "push",
                 "created_at": "2026-12-15T10:05:00Z"}
        self.assertTrue(ri.newer_run_in(run(), [later]))

    def test_ignores_itself_other_branches_events_and_older_runs(self):
        runs = [
            run(),
            {"id": 12, "head_branch": "feature", "event": "push", "created_at": "2026-12-15T11:00:00Z"},
            {"id": 13, "head_branch": "main", "event": "pull_request", "created_at": "2026-12-15T11:00:00Z"},
            {"id": 9, "head_branch": "main", "event": "push", "created_at": "2026-12-15T09:00:00Z"},
        ]
        self.assertFalse(ri.newer_run_in(run(), runs))


if __name__ == "__main__":
    unittest.main()
