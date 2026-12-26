# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
from __future__ import annotations

import json
import os
import re
import sys
import urllib.error
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any

CONFIG_PATH = Path(__file__).with_name("config.json")
API = os.environ.get("GITHUB_API_URL", "https://api.github.com")

PROJECT_QUERY = """
query($owner: String!, $number: Int!) {
  organization(login: $owner) {
    projectV2(number: $number) {
      id
      title
      fields(first: 50) {
        nodes {
          ... on ProjectV2FieldCommon { id name }
          ... on ProjectV2SingleSelectField { options { id name } }
        }
      }
    }
  }
}
"""

ITEM_PARTS = """
fragment itemParts on ProjectV2Item {
  id
  isArchived
  project { id }
  fieldValues(first: 50) {
    nodes {
      ... on ProjectV2ItemFieldSingleSelectValue { name field { ... on ProjectV2FieldCommon { name } } }
      ... on ProjectV2ItemFieldTextValue { text field { ... on ProjectV2FieldCommon { name } } }
    }
  }
}
"""

CONTENT_QUERY = """
query($owner: String!, $repo: String!, $number: Int!) {
  repository(owner: $owner, name: $repo) {
    issueOrPullRequest(number: $number) {
      kind: __typename
      ... on Issue {
        id number title body closed closedAt stateReason(enableDuplicate: true)
        author { login kind: __typename }
        labels(first: 100) { nodes { name } }
        assignees(first: 10) { nodes { login } }
        assignedBefore: timelineItems(first: 1, itemTypes: [ASSIGNED_EVENT]) { nodes { kind: __typename } }
        fixes: closedByPullRequestsReferences(first: 10, includeClosedPrs: true) { nodes { merged closed } }
        projectItems(first: 20, includeArchived: true) { nodes { ...itemParts } }
      }
      ... on PullRequest {
        id number title body closed closedAt isDraft merged baseRefName headRefName
        author { login kind: __typename }
        labels(first: 100) { nodes { name } }
        assignees(first: 10) { nodes { login } }
        assignedBefore: timelineItems(first: 1, itemTypes: [ASSIGNED_EVENT]) { nodes { kind: __typename } }
        reviews: latestOpinionatedReviews(first: 50, writersOnly: true) { nodes { state author { login } } }
        files(first: 100) { totalCount nodes { path } }
        projectItems(first: 20, includeArchived: true) { nodes { ...itemParts } }
      }
    }
  }
}
""" + ITEM_PARTS

BOARD_QUERY = """
query($project: ID!, $after: String) {
  node(id: $project) {
    ... on ProjectV2 {
      items(first: 100, after: $after) {
        pageInfo { hasNextPage endCursor }
        nodes {
          ...itemParts
          content {
            kind: __typename
            ... on Issue { number closed closedAt repository { nameWithOwner } }
            ... on PullRequest { number closed closedAt merged baseRefName repository { nameWithOwner } }
          }
        }
      }
    }
  }
}
""" + ITEM_PARTS

ADD_ITEM = """
mutation($project: ID!, $content: ID!) {
  addProjectV2ItemById(input: {projectId: $project, contentId: $content}) { item { id } }
}
"""

SET_VALUE = """
mutation($project: ID!, $item: ID!, $field: ID!, $value: ProjectV2FieldValue!) {
  updateProjectV2ItemFieldValue(input: {projectId: $project, itemId: $item, fieldId: $field, value: $value}) {
    clientMutationId
  }
}
"""

CLEAR_VALUE = """
mutation($project: ID!, $item: ID!, $field: ID!) {
  clearProjectV2ItemFieldValue(input: {projectId: $project, itemId: $item, fieldId: $field}) { clientMutationId }
}
"""

ARCHIVE_ITEM = """
mutation($project: ID!, $item: ID!) {
  archiveProjectV2Item(input: {projectId: $project, itemId: $item}) { clientMutationId }
}
"""

UNARCHIVE_ITEM = """
mutation($project: ID!, $item: ID!) {
  unarchiveProjectV2Item(input: {projectId: $project, itemId: $item}) { clientMutationId }
}
"""


class ApiError(Exception):
    """A request to GitHub failed."""


class GitHub:
    """The few API calls this script needs."""

    def __init__(self, token: str) -> None:
        self._token = token

    def rest(self, method: str, path: str, data: dict | None = None) -> Any:
        request = urllib.request.Request(
            f"{API}{path}",
            method=method,
            data=None if data is None else json.dumps(data).encode(),
            headers={
                "Authorization": f"Bearer {self._token}",
                "Accept": "application/vnd.github+json",
                "Content-Type": "application/json",
                "User-Agent": "parsecore-bot",
            },
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.loads(response.read() or b"null")
        except urllib.error.HTTPError as error:
            detail = error.read().decode(errors="replace")[:300]
            raise ApiError(f"{method} {path}: {error.code} {detail}") from error
        except urllib.error.URLError as error:
            raise ApiError(f"{method} {path}: {error.reason}") from error

    def graphql(self, query: str, **variables: Any) -> dict:
        answer = self.rest("POST", "/graphql", {"query": query, "variables": variables})
        if answer.get("errors"):
            raise ApiError("; ".join(e.get("message", "unknown error") for e in answer["errors"]))
        return answer["data"]


def _nodes(connection: dict | None) -> list[dict]:
    return [node for node in (connection or {}).get("nodes") or [] if node]


def labels_of(content: dict) -> set[str]:
    """Return the names of all labels."""
    return {label["name"] for label in _nodes(content.get("labels"))}


def block_reason(cfg: dict, labels: set[str]) -> str | None:
    """Return why something is blocked, or ``None`` if no label says so."""
    return next((why for label, why in cfg["blocked_by"].items() if label in labels), None)


def is_dropped(content: dict) -> bool:
    """Return whether this was closed unfinished. Such items are archived."""
    if not content["closed"]:
        return False
    if content["kind"] == "PullRequest":
        return not content["merged"]
    return content.get("stateReason") in {"NOT_PLANNED", "DUPLICATE"}


def _review_state(cfg: dict, content: dict) -> str | None:
    """Return ``changes``, ``approved``, ``partly``, ``dismissed`` or ``None``.

    Every maintainer has to approve, except for the author: GitHub doesn't let
    anyone approve their own pull request.
    """
    reviews = _nodes(content.get("reviews"))
    states = {review["state"] for review in reviews}
    if "CHANGES_REQUESTED" in states:
        return "changes"
    if "APPROVED" in states:
        approved = {(r.get("author") or {}).get("login") for r in reviews if r["state"] == "APPROVED"}
        needed = set(cfg["assign"]["maintainers"]) - {(content.get("author") or {}).get("login")}
        return "approved" if needed <= approved else "partly"
    return "dismissed" if "DISMISSED" in states else None


def next_status(cfg: dict, content: dict, values: dict[str, str], reopened: bool = False) -> str | None:
    """Return the status an item should have, or ``None`` to leave it alone.

    Items usually only move forward, so a card that a maintainer has moved ahead
    stays there. Drafts, requested changes, withdrawn approvals and reopened
    issues can go back.
    """
    status, fields = cfg["status"], cfg["fields"]
    order = [status[key] for key in
             ("issue", "todo", "progress", "ready", "approved", "merged", "live")]
    current = values.get(fields["status"])
    labels = labels_of(content)
    rank = order.index(current) if current in order else -1

    def forward(target: str) -> str | None:
        return target if order.index(target) > rank else None

    is_pull = content["kind"] == "PullRequest"
    if content["closed"]:
        if is_pull:
            return forward(status["live" if content["baseRefName"] == cfg["live_branch"] else "merged"])
        fixed = any(pull["merged"] for pull in _nodes(content.get("fixes")))
        return forward(status["merged" if fixed else "ready"])

    if block_reason(cfg, labels):
        return status["blocked"] if current != status["blocked"] else None
    if current == status["blocked"] and values.get(fields["block_reason"]) not in cfg["blocked_by"].values():
        return None

    if is_pull:
        review = _review_state(cfg, content)
        if content["isDraft"] or review == "changes":
            return status["progress"] if current != status["progress"] else None
        if review == "approved":
            return forward(status["merged"])
        if rank >= order.index(status["merged"]):
            rank = -1
        return forward(status["approved" if review == "partly" else "ready"])

    if reopened or rank >= order.index(status["merged"]):
        rank = -1
    if "Status: In Progress" in labels or any(not pull["closed"] for pull in _nodes(content.get("fixes"))):
        return forward(status["progress"])
    return forward(status["todo" if "Status: Confirmed" in labels else "issue"])


def ruleset_of(cfg: dict, content: dict) -> str | None:
    """Return the ruleset, or ``None`` if the change doesn't belong to exactly one."""
    names = cfg["rulesets"]
    if content["kind"] == "Issue":
        answer = re.search(r"^### Game mode\s+(osu!\w*)", content["body"] or "", re.MULTILINE)
        if answer and answer.group(1) in names.values():
            return answer.group(1)
        return names["issue"]
    scope = re.match(r"[a-z]+\((\w+)\)", content["title"])
    if scope and scope.group(1) in names and scope.group(1) != "issue":
        return names[scope.group(1)]
    files = content["files"]
    paths = [file["path"] for file in _nodes(files)]
    if not paths or files["totalCount"] > len(paths):
        return None
    if all(path.startswith(".github/") for path in paths):
        return names["ci"]
    modes = {match.group(1) for path in paths if (match := re.match(r"src/(osu|taiko|catch|mania)/", path))}
    return names[modes.pop()] if len(modes) == 1 else None


def field_values(cfg: dict, content: dict, values: dict[str, str], reopened: bool = False) -> dict[str, str | None]:
    """Return the fields that need a new value. ``None`` clears a field.

    Values that a maintainer filled in are kept. Only the status, the approval
    and a breaking change that was found later can replace them.
    """
    fields, options, labels = cfg["fields"], cfg["options"], labels_of(content)
    changes: dict[str, str | None] = {}

    def fill(key: str, value: str | None) -> None:
        if value and not values.get(fields[key]):
            changes[fields[key]] = value

    def replace(key: str, value: str) -> None:
        if values.get(fields[key]) != value:
            changes[fields[key]] = value

    status = next_status(cfg, content, values, reopened)
    if status:
        replace("status", status)

    reason = None if content["closed"] else block_reason(cfg, labels)
    if reason:
        fill("block_reason", reason)
    elif values.get(fields["block_reason"]) in cfg["blocked_by"].values():
        changes[fields["block_reason"]] = None

    fill("ruleset", ruleset_of(cfg, content))
    fill("impact", ", ".join(text for label, text in cfg["impact"].items() if label in labels))

    if content["kind"] == "Issue":
        fill("planned", options["yes" if labels & set(cfg["planned_labels"]) else "no"])
        return changes

    fill("planned", options["no" if reason else "yes"])
    review = "approved" if content["merged"] else _review_state(cfg, content)
    if review:
        replace("approval", options[{"approved": "approved", "changes": "rejected"}.get(review, "waiting")])
    else:
        fill("approval", options["waiting"])
    if re.match(r"[a-z]+(\([^)]*\))?!:", content["title"]) or labels & {"Breaking Change", "Semver: Major"}:
        replace("breaking", options["yes"])
    else:
        fill("breaking", options["no"])
    return changes


def assignee_for(cfg: dict, content: dict) -> str | None:
    """Return who to assign, or ``None`` for nobody.

    This only happens once, so nobody comes back after being removed by hand.
    """
    if content["closed"] or _nodes(content["assignees"]) or _nodes(content["assignedBefore"]):
        return None
    people = cfg["assign"]["maintainers"]
    author = (content.get("author") or {}).get("login")
    if author in people:
        return author
    labels = labels_of(content)
    for label, person in cfg["assign"]["by_label"].items():
        if label in labels:
            return person
    return people[content["number"] % len(people)] if people else None


def _values(item: dict) -> dict[str, str]:
    return {
        value["field"]["name"]: value.get("name") or value.get("text") or ""
        for value in _nodes(item.get("fieldValues")) if value.get("field")
    }


class Board:
    """A GitHub project and the changes the bot makes to it."""

    def __init__(self, github: Any, cfg: dict, owner: str) -> None:
        self.github, self.cfg, self.owner = github, cfg, owner
        organization = github.graphql(PROJECT_QUERY, owner=owner, number=cfg["number"])["organization"]
        project = (organization or {}).get("projectV2")
        if not project:
            raise ApiError(f"there is no project {cfg['number']}, or the app isn't allowed to see it")
        self.id = project["id"]
        self.fields = {field["name"]: field for field in _nodes(project["fields"]) if "name" in field}
        self._warned: set[str] = set()

    def _warn(self, text: str) -> None:
        if text not in self._warned:
            self._warned.add(text)
            print(f"::warning::{text}")

    def write(self, item_id: str, changes: dict[str, str | None]) -> None:
        """Write the values and skip fields that the project doesn't have."""
        for name, value in changes.items():
            field = self.fields.get(name)
            if field is None:
                self._warn(f"The project has no field called {name!r}.")
                continue
            where = {"project": self.id, "item": item_id, "field": field["id"]}
            if value is None:
                self.github.graphql(CLEAR_VALUE, **where)
            elif "options" in field:
                option = next((o["id"] for o in field["options"] if o["name"] == value), None)
                if option is None:
                    self._warn(f"The field {name!r} has no option called {value!r}.")
                    continue
                self.github.graphql(SET_VALUE, **where, value={"singleSelectOptionId": option})
            else:
                self.github.graphql(SET_VALUE, **where, value={"text": value})
            print(f"  {name}: {value or 'cleared'}")

    def sync(self, repo: str, number: int, reopened: bool = False) -> None:
        """Update one issue or pull request in the project."""
        data = self.github.graphql(CONTENT_QUERY, owner=self.owner, repo=repo, number=number)
        content = data["repository"]["issueOrPullRequest"]
        print(f"{content['kind']} {number}")
        if self.cfg["skip_bots"] and (content.get("author") or {}).get("kind") == "Bot":
            print("  skipped, because a bot opened it")
            return

        item = next((i for i in _nodes(content["projectItems"]) if i["project"]["id"] == self.id), None)
        if is_dropped(content):
            if item and not item["isArchived"]:
                self.github.graphql(ARCHIVE_ITEM, project=self.id, item=item["id"])
                print("  archived, because it was closed unfinished")
            return
        if item is None:
            added = self.github.graphql(ADD_ITEM, project=self.id, content=content["id"])
            item = {"id": added["addProjectV2ItemById"]["item"]["id"], "isArchived": False}
            print("  added to the project")
        elif item["isArchived"]:
            if content["closed"]:
                return
            self.github.graphql(UNARCHIVE_ITEM, project=self.id, item=item["id"])
            print("  restored from the archive")

        self.write(item["id"], field_values(self.cfg, content, _values(item), reopened))

        person = assignee_for(self.cfg, content)
        if person:
            path = f"/repos/{self.owner}/{repo}/issues/{number}/assignees"
            self.github.rest("POST", path, {"assignees": [person]})
            print(f"  assigned to {person}")

        if content["kind"] == "PullRequest" and content["merged"] and content["baseRefName"] == self.cfg["live_branch"]:
            self.deploy(repo, content["headRefName"], content["closedAt"])

    def deploy(self, repo: str, branch: str, moment: str) -> None:
        """Mark everything as deployed that was released with ``branch``."""
        status, field = self.cfg["status"], self.cfg["fields"]["status"]
        after = None
        while True:
            page = self.github.graphql(BOARD_QUERY, project=self.id, after=after)["node"]["items"]
            for item in _nodes(page):
                content = item.get("content") or {}
                if (content.get("repository") or {}).get("nameWithOwner") != f"{self.owner}/{repo}":
                    continue
                if item["isArchived"] or not content["closed"] or content["closedAt"] > moment:
                    continue
                if content["kind"] == "PullRequest" and content["baseRefName"] != branch:
                    continue
                if _values(item).get(field) in {status["ready"], status["merged"]}:
                    print(f"{content['kind']} {content['number']} is now live")
                    self.write(item["id"], {field: status["live"]})
            if not page["pageInfo"]["hasNextPage"]:
                return
            after = page["pageInfo"]["endCursor"]


def _current_numbers(github: GitHub, repository: str) -> list[int]:
    """Return the number of everything that is open or has changed in the last two days."""
    since = (datetime.now(timezone.utc) - timedelta(days=2)).strftime("%Y-%m-%dT%H:%M:%SZ")
    numbers: set[int] = set()
    for which in ("state=open", f"state=all&since={since}"):
        page = 1
        while True:
            found = github.rest("GET", f"/repos/{repository}/issues?{which}&per_page=100&page={page}")
            numbers.update(entry["number"] for entry in found)
            if len(found) < 100:
                break
            page += 1
    return sorted(numbers)


def _run_ci(cfg: dict) -> int:
    if not cfg["enabled"]:
        print("the project is switched off in config.json")
        return 0
    by_hand = os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
    token = os.environ.get("GH_TOKEN")
    if not token:
        print("::warning::The app can't edit projects yet. Check that APP_ID and APP_PRIVATE_KEY are set. Then give "
              "the app read and write access to organization projects, and accept the new permission for O-Lib.")
        return 1 if by_hand else 0

    event_path = os.environ.get("GITHUB_EVENT_PATH")
    event = json.loads(Path(event_path).read_text(encoding="utf-8")) if event_path else {}
    repository = os.environ["GITHUB_REPOSITORY"]
    owner, repo = repository.split("/")
    github = GitHub(token)
    try:
        board = Board(github, cfg, owner)
        subject = event.get("pull_request") or event.get("issue")
        if subject:
            board.sync(repo, subject["number"], event.get("action") == "reopened")
            return 0
        failed = 0
        for number in _current_numbers(github, repository):
            try:
                board.sync(repo, number)
            except ApiError as error:
                failed += 1
                print(f"::error::{number}: {error}")
        return 1 if failed else 0
    except ApiError as error:
        print(f"::error::{error}", file=sys.stderr)
        return 1


class _FakeGitHub:
    """Answers like GitHub and remembers what was changed."""

    def __init__(self, cfg: dict, content: dict, board: list[dict] | None = None) -> None:
        self.content, self.board, self.calls = content, board or [], []
        names = {cfg["fields"][key]: values for key, values in {
            "status": cfg["status"].values(),
            "ruleset": cfg["rulesets"].values(),
            "planned": ("Yes", "No"),
            "approval": ("Approval Waiting", "No Approval", "Approved"),
            "breaking": ("Yes", "No"),
        }.items()}
        self.fields = [{"id": n, "name": n, "options": [{"id": v, "name": v} for v in vs]} for n, vs in names.items()]
        self.fields += [{"id": cfg["fields"][k], "name": cfg["fields"][k]} for k in ("block_reason", "impact")]

    def rest(self, method: str, path: str, data: dict | None = None) -> Any:
        self.calls.append(("assign", *data["assignees"]))

    def graphql(self, query: str, **variables: Any) -> dict:
        if query == PROJECT_QUERY:
            return {"organization": {"projectV2": {"id": "P", "fields": {"nodes": self.fields}}}}
        if query == CONTENT_QUERY:
            return {"repository": {"issueOrPullRequest": self.content}}
        if query == BOARD_QUERY:
            return {"node": {"items": {"nodes": self.board, "pageInfo": {"hasNextPage": False}}}}
        if query == ADD_ITEM:
            self.calls.append(("add",))
            return {"addProjectV2ItemById": {"item": {"id": "new"}}}
        kind = {SET_VALUE: "set", CLEAR_VALUE: "clear", ARCHIVE_ITEM: "archive", UNARCHIVE_ITEM: "unarchive"}[query]
        value = variables.get("value") or {}
        self.calls.append((kind, variables["item"], *filter(None, (variables.get("field"), *value.values()))))
        return {}


def _issue(**changes: Any) -> dict:
    labels = changes.pop("labels", [])
    return {"kind": "Issue", "id": "I", "number": 11, "title": "Wrong pp", "body": "", "closed": False,
            "closedAt": None, "stateReason": None, "author": {"login": "octocat", "kind": "User"},
            "labels": {"nodes": [{"name": n} for n in labels]}, "assignees": {"nodes": []},
            "assignedBefore": {"nodes": []}, "fixes": {"nodes": []}, "projectItems": {"nodes": []}} | changes


def _pull(**changes: Any) -> dict:
    paths = changes.pop("paths", ["src/catch/pp.rs"])
    reviews = changes.pop("reviews", {})
    pull = {"kind": "PullRequest", "title": "fix(pp): correct a value", "isDraft": False, "merged": False,
            "baseRefName": "master", "headRefName": "fix", 
            "reviews": {"nodes": [{"state": s, "author": {"login": who}} for who, s in reviews.items()]},
            "files": {"totalCount": len(paths), "nodes": [{"path": p} for p in paths]}}
    return _issue(**(pull | changes))


def _self_test(cfg: dict) -> int:
    ok = True

    def check(label: str, got: Any, expected: Any) -> None:
        nonlocal ok
        if got != expected:
            ok = False
        print(f"  [{'ok' if got == expected else 'FAIL'}] {label}: {got!r}")

    status, fields = cfg["status"], cfg["fields"]
    name = fields["status"]

    def moved(content: dict, current: str | None = None, reopened: bool = False, **more: str) -> str | None:
        return next_status(cfg, content, ({name: status[current]} if current else {}) | more, reopened)

    check("new issue", moved(_issue()), status["issue"])
    check("confirmed issue", moved(_issue(labels=["Status: Confirmed"]), "issue"), status["todo"])
    check("issue moved by hand stays", moved(_issue(labels=["Status: Confirmed"]), "progress"), None)
    check("open pull request fixes the issue", moved(_issue(fixes={"nodes": [{"merged": False, "closed": False}]}), "todo"),
          status["progress"])
    done = {"closed": True, "stateReason": "COMPLETED"}
    check("issue closed by hand", moved(_issue(**done), "progress"), status["ready"])
    check("issue closed by a merge", moved(_issue(**done, fixes={"nodes": [{"merged": True, "closed": True}]})),
          status["merged"])
    check("reopened issue starts again", moved(_issue(), "ready", reopened=True), status["issue"])
    check("draft", moved(_pull(isDraft=True)), status["progress"])
    check("draft again", moved(_pull(isDraft=True), "approved"), status["progress"])
    check("ready for review", moved(_pull(), "progress"), status["ready"])
    first, second = cfg["assign"]["maintainers"]
    ours = {"author": {"login": first, "kind": "User"}, "reviews": {second: "APPROVED"}}
    both = {first: "APPROVED", second: "APPROVED"}
    check("our own needs one approval", moved(_pull(**ours), "ready"), status["merged"])
    check("our own that was stuck", moved(_pull(**ours), "approved"), status["merged"])
    check("others need both, one approved", moved(_pull(reviews={second: "APPROVED"}), "ready"), status["approved"])
    check("others need both, both approved", moved(_pull(reviews=both), "approved"), status["merged"])
    check("someone else can't replace a maintainer",
          moved(_pull(reviews={first: "APPROVED", "octodog": "APPROVED"}), "ready"), status["approved"])
    check("approval withdrawn", moved(_pull(**ours | {"reviews": {second: "DISMISSED"}}), "merged"), status["ready"])
    check("changes requested", moved(_pull(reviews={first: "APPROVED", second: "CHANGES_REQUESTED"}), "approved"),
          status["progress"])
    for label, reviews, answer in (("one of two", {second: "APPROVED"}, "waiting"), ("both", both, "approved"),
                                   ("changes", {second: "CHANGES_REQUESTED"}, "rejected")):
        check(f"approval field, {label}", field_values(cfg, _pull(reviews=reviews), {})[fields["approval"]],
              cfg["options"][answer])
    check("merged to master", moved(_pull(closed=True, merged=True), "approved"), status["merged"])
    check("merged to release", moved(_pull(closed=True, merged=True, baseRefName=cfg["live_branch"])), status["live"])
    check("deployed stays deployed", moved(_pull(closed=True, merged=True), "live"), None)
    blocked = _pull(labels=["Status: Blocked"])
    check("blocked", moved(blocked, "ready"), status["blocked"])
    reason = {fields["block_reason"]: cfg["blocked_by"]["Status: Blocked"]}
    check("no longer blocked", moved(_pull(), "blocked", **reason), status["ready"])
    check("blocked by hand stays", moved(_pull(), "blocked", **{fields["block_reason"]: "waits for osu!"}), None)

    check("ruleset from the files", ruleset_of(cfg, _pull()), "osu!catch")
    check("ruleset from the title", ruleset_of(cfg, _pull(title="fix(taiko): x")), "osu!taiko")
    check("several rulesets", ruleset_of(cfg, _pull(paths=["src/osu/a.rs", "src/mania/b.rs"])), None)
    check("workflows", ruleset_of(cfg, _pull(title="docs: x", paths=[".github/a.yml"])), "CI")
    check("ruleset from the issue form",
          ruleset_of(cfg, _issue(body="### Game mode\n\nosu!mania (converted from osu!)\n")), "osu!mania")
    check("other issue", ruleset_of(cfg, _issue()), "Tasks (Issues)")

    kept = {name: status["progress"], fields["impact"]: "pp-dev", fields["breaking"]: "Yes", fields["planned"]: "Yes",
            fields["approval"]: "Approval Waiting"}
    check("filled in by hand stays", field_values(cfg, _pull(isDraft=True, title="feat(pp): x", labels=["Scope: PP"],
          paths=["src/osu/a.rs", "src/taiko/b.rs"]), kept), {})
    check("breaking change", field_values(cfg, _pull(title="feat(pp)!: x"), {})[fields["breaking"]], "Yes")

    check("author is a maintainer", assignee_for(cfg, _pull(author={"login": "DevilPedrow"})), "DevilPedrow")
    check("takes turns", {assignee_for(cfg, _issue(number=n)) for n in (10, 11)}, set(cfg["assign"]["maintainers"]))
    check("removed on purpose", assignee_for(cfg, _issue(assignedBefore={"nodes": [{"kind": "AssignedEvent"}]})), None)

    def run(content: dict, board: list[dict] | None = None) -> list[tuple]:
        fake = _FakeGitHub(cfg, content, board)
        Board(fake, cfg, "O-Lib").sync("parsecore-rust", content["number"])
        return fake.calls

    def card(content: dict, key: str, item: str = "old") -> dict:
        return {"id": item, "isArchived": False, "project": {"id": "P"}, "content": content,
                "fieldValues": {"nodes": [{"name": status[key], "field": {"name": name}}]}}

    calls = run(_issue(labels=["Type: Bug", "Scope: PP"]))
    check("new issue is added", calls[0], ("add",))
    check("and gets a status", ("set", "new", name, status["issue"]) in calls, True)
    check("and somebody", calls[-1][0], "assign")
    dropped = _issue(closed=True, stateReason="NOT_PLANNED")
    check("not planned and not on the board", run(dropped), [])
    check("not planned leaves the board", run(dropped | {"projectItems": {"nodes": [card({}, "issue")]}}),
          [("archive", "old")])
    check("bots are skipped", run(_pull(author={"login": "renovate", "kind": "Bot"})), [])

    def closed(number: int, base: str, when: str, repo: str = "parsecore-rust") -> dict:
        return {"kind": "PullRequest", "number": number, "closed": True, "closedAt": when, "merged": True,
                "baseRefName": base, "repository": {"nameWithOwner": f"O-Lib/{repo}"}}

    board = [card(closed(1, "master", "2026-01-01T00:00:00Z"), "merged", "live"),
             card(closed(2, "pp-dev", "2026-01-01T00:00:00Z"), "merged", "other branch"),
             card(closed(3, "master", "2026-01-03T00:00:00Z"), "merged", "too late"),
             card(closed(4, "master", "2026-01-01T00:00:00Z", "parsecore-js"), "merged", "other repo")]
    release = _pull(closed=True, merged=True, closedAt="2026-01-02T00:00:00Z", headRefName="master",
                    baseRefName=cfg["live_branch"])
    check("a release only moves what is in it",
          [c[1] for c in run(release, board) if c[0] == "set" and c[-1] == status["live"]], ["new", "live"])
    return 0 if ok else 1


def main() -> int:
    cfg = json.loads(CONFIG_PATH.read_text(encoding="utf-8"))["project"]
    if "--self-test" in sys.argv:
        return _self_test(cfg)
    return _run_ci(cfg)


if __name__ == "__main__":
    raise SystemExit(main())
