#!/usr/bin/env python3
"""Re-run the jobs of a workflow run that never got a runner.

GitHub sometimes fails or cancels a job before any runner picks it up (most
often a macOS job): the job ends with no completed steps, not even "Set up
job". Re-running the failed jobs is then the right fix, and this script does
it automatically, from .github/workflows/rerun-infra.yml.

It never re-runs a real failure. A run is re-run only when all of these hold:

- the run concluded `failure`, `cancelled`, `timed_out` or `startup_failure`;
- its attempt is below MAX_ATTEMPTS, so a broken runner pool gets two retries
  and then a human;
- no newer run of the same workflow exists for the same branch and event,
  so a run cancelled because a later push superseded it stays cancelled;
- it has at least one failed job, and every failed job has zero completed
  steps. One job that ran and failed (or was cancelled while running) blocks
  the re-run, because then a person needs to look at it.

The decision logic is the pure functions below; tests are in
test_rerun_infra.py. The GitHub API calls use only the standard library.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.parse
import urllib.request
from dataclasses import dataclass

MAX_ATTEMPTS = 3
FAILED_RUN_CONCLUSIONS = {"failure", "cancelled", "timed_out", "startup_failure"}
FAILED_JOB_CONCLUSIONS = {"failure", "cancelled", "timed_out", "startup_failure"}
API = "https://api.github.com"


@dataclass(frozen=True)
class Decision:
    rerun: bool
    reason: str


def completed_steps(job: dict) -> int:
    """The steps a runner actually executed (skipped steps do not count)."""
    return sum(
        1
        for step in job.get("steps") or []
        if step.get("status") == "completed" and step.get("conclusion") != "skipped"
    )


def never_ran(job: dict) -> bool:
    """True when no runner ever executed the job."""
    return completed_steps(job) == 0


def failed_jobs(jobs: list[dict]) -> list[dict]:
    return [job for job in jobs if job.get("conclusion") in FAILED_JOB_CONCLUSIONS]


def decide(run: dict, jobs: list[dict], newer_run_exists: bool) -> Decision:
    """Whether to re-run the failed jobs of `run`, and why."""
    conclusion = run.get("conclusion")
    if conclusion not in FAILED_RUN_CONCLUSIONS:
        return Decision(False, f"run concluded {conclusion!r}, nothing to retry")
    attempt = int(run.get("run_attempt") or 1)
    if attempt >= MAX_ATTEMPTS:
        return Decision(False, f"attempt {attempt} reached the limit of {MAX_ATTEMPTS}")
    if newer_run_exists:
        return Decision(False, "a newer run of this workflow superseded it")
    if any(job.get("status") != "completed" for job in jobs):
        return Decision(False, "some jobs have not completed yet")
    failed = failed_jobs(jobs)
    if not failed:
        return Decision(False, "no failed or cancelled jobs")
    ran = [job for job in failed if not never_ran(job)]
    if ran:
        names = ", ".join(sorted(job.get("name", "?") for job in ran))
        return Decision(False, f"real failures need a person: {names}")
    names = ", ".join(sorted(job.get("name", "?") for job in failed))
    return Decision(True, f"no runner ever ran: {names}")


def newer_run_in(run: dict, runs: list[dict]) -> bool:
    """True when `runs` holds a later run for the same branch and event."""
    created = run.get("created_at") or ""
    return any(
        other.get("id") != run.get("id")
        and other.get("head_branch") == run.get("head_branch")
        and other.get("event") == run.get("event")
        and (other.get("created_at") or "") > created
        for other in runs
    )


# --- GitHub API -------------------------------------------------------------


def request(method: str, path: str, token: str) -> dict:
    req = urllib.request.Request(
        f"{API}{path}",
        method=method,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "termite-rerun-infra",
        },
    )
    with urllib.request.urlopen(req, timeout=30) as response:
        body = response.read()
    return json.loads(body) if body else {}


def list_jobs(repo: str, run_id: int, attempt: int, token: str) -> list[dict]:
    jobs: list[dict] = []
    page = 1
    while True:
        data = request(
            "GET",
            f"/repos/{repo}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100&page={page}",
            token,
        )
        batch = data.get("jobs", [])
        jobs.extend(batch)
        if len(batch) < 100:
            return jobs
        page += 1


def later_runs(repo: str, run: dict, token: str) -> list[dict]:
    query = urllib.parse.urlencode(
        {
            "branch": run.get("head_branch") or "",
            "event": run.get("event") or "",
            "created": f">{run.get('created_at')}",
            "per_page": 20,
        }
    )
    data = request(
        "GET", f"/repos/{repo}/actions/workflows/{run['workflow_id']}/runs?{query}", token
    )
    return data.get("workflow_runs", [])


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", required=True, help="owner/name")
    parser.add_argument("--run-id", required=True, type=int)
    parser.add_argument("--dry-run", action="store_true", help="decide but do not re-run")
    args = parser.parse_args(argv)

    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if not token:
        print("GITHUB_TOKEN is not set", file=sys.stderr)
        return 2

    run = request("GET", f"/repos/{args.repo}/actions/runs/{args.run_id}", token)
    attempt = int(run.get("run_attempt") or 1)
    jobs = list_jobs(args.repo, args.run_id, attempt, token)
    newer = newer_run_in(run, later_runs(args.repo, run, token))
    decision = decide(run, jobs, newer)

    print(f"{run.get('name')} run {args.run_id} attempt {attempt}: {decision.reason}")
    for job in failed_jobs(jobs):
        print(f"  {job.get('name')}: {job.get('conclusion')}, {completed_steps(job)} completed steps")
    if decision.rerun and not args.dry_run:
        request("POST", f"/repos/{args.repo}/actions/runs/{args.run_id}/rerun-failed-jobs", token)
        print("Re-ran the failed jobs.")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as handle:
            verb = "Re-ran" if decision.rerun and not args.dry_run else "Did not re-run"
            handle.write(f"{verb} [{run.get('name')} #{run.get('run_number')}]"
                         f"({run.get('html_url')}) attempt {attempt}: {decision.reason}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
