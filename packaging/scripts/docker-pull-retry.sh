#!/usr/bin/env bash
# Pulls container images, waiting and trying again when the registry refuses.
# Amazon ECR Public limits anonymous pulls per address, and GitHub runners
# share theirs ("toomanyrequests: Rate exceeded").
#
# Usage: docker-pull-retry.sh IMAGE...
# DOCKER_PULL_DELAYS overrides the waits between tries, in seconds.
set -euo pipefail

read -r -a delays <<<"${DOCKER_PULL_DELAYS:-15 30 60 120 240}"

for image in "$@"; do
    try=0
    until docker pull --quiet "$image"; do
        if [ "$try" -ge "${#delays[@]}" ]; then
            echo "could not pull $image after $((try + 1)) tries" >&2
            exit 1
        fi
        echo "pull of $image failed; trying again in ${delays[$try]}s" >&2
        sleep "${delays[$try]}"
        try=$((try + 1))
    done
done
