# Presenting VoteHub

The demo scenario of
[gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713), step by step
([DESIGN §1](DESIGN.md#1-demo-scenario)). It takes about 15 minutes.

## Before the audience comes

1. Start one of the demos:

   | | `make demo-switch` | `make demo-accounts` |
   |---|---|---|
   | Good for | a short demo | showing real sign-in too |
   | Web UI | <http://localhost:8058> | <http://localhost:8068> |
   | Change the user | menu with your name → **Switch user** | a private window or browser profile for each user |
   | Password | none | `votehub-demo` for everybody |
   | Webhook receiver, seen from VoteHub | `http://receiver:8074` | `http://receiver:8074` |
   | Webhook receiver, for you | <http://localhost:8054/requests> | <http://localhost:8064/requests> |

   The first start compiles the server: do it the day before.
2. Check it: `make demo-switch-scenario` or `make demo-accounts-scenario` plays all nine
   steps in a minute or two. It leaves one released election behind.
3. Open one browser window for each user of the table below, and a terminal in this
   repository. With `demo-switch`, use separate windows as well: private windows or
   profiles, because a window shows one user at a time.
4. Add the webhook as `nb.admin`: Vote Admin → **Webhooks** → **Add webhook**. Name
   *Student portal*, endpoint URL `http://receiver:8074/portal`, a signing secret of your
   choice, event `results.released`. Try it with **Send test delivery**.

   The server keeps the secret in memory: after a restart, use **Rotate the secret**.

## Who is who

| User | Who | In the demo |
|------|-----|-------------|
| `nb.manager` | Marcus Okafor, election manager at Northbridge | runs the election; as staff, cannot vote in it |
| `nb.voter1` | Vera Chen, engineering student | votes first |
| `nb.voter2` | Victor Patel, engineering student | votes while the Results Engine is stopped |
| `nb.voter3` | Vincent Garcia, engineering student | votes while the Results Engine is stopped |
| `sg.admin` | Tom Abbott, administrator of Southgate University | must not see the election |
| `nb.admin` | Tara Allen, administrator of Northbridge | the webhook |
| `platform.admin` | Paul Adams, product administrator | sees both universities |

## The script

### 1. A manager opens an election

As `nb.manager`, Vote Admin → **Elections** → new election:

* title *Faculty council*, one question *Who should represent us?* with two options;
* under *Send to groups*, **Students** (3 voters);
* a quorum of 50 %, *Open ballot*, results *After release*.

**Save draft**, then **Open voting**. Stay on the **Live dashboard** tab: 0 of 3.

*Say:* the list of voters is frozen now. Somebody who joins the group later cannot vote.

### 2. A student votes

As `nb.voter1`, My VoteHub: the election is under *Open for you* without a reload.
**Vote now**, choose, **Submit ballot**. Put the manager's window next to it: the turnout
moves to 33.3 % within two seconds.

*Say:* the ballot goes from Ballot Box through Event Broker to the Results Engine, and its
count through Event Broker to the browser. The page does not poll.

### 3. A second ballot is refused

Copy the address of the ballot, and open it again as `nb.voter1`: *You have already voted*.

*Say:* the page is only polite. The server takes one ballot for each voter, also when ten
arrive at once.

### 4. A staff member cannot vote

Open the same address as `nb.manager`: *You are not eligible to vote*.

*Say:* running an election does not give the right to vote in it.

### 5. Another university sees nothing

As `sg.admin`, Vote Admin → **Elections**: *Faculty council* is not there. The ballot's
address says *Election not found*, not *forbidden*: Southgate does not learn that it exists.

### 6. Stop the Results Engine

This is step 7 of the scenario; it comes first because it needs an open election.

1. In the terminal:

   ```bash
   make demo-switch-engine-stop
   ```

   With the other demo, `make demo-accounts-engine-stop`.
2. Vote as `nb.voter2` and `nb.voter3`. Both ballots are accepted. The dashboard stays at
   33.3 %.
3. Start it again:

   ```bash
   make demo-switch-engine-start
   ```

   The dashboard goes to 100 %, 3 of 3.

*Say:* nothing was lost while the engine was away, because the ballots waited in Event
Broker, and nothing was counted twice, because the engine remembers what it has counted.

### 7. Close, compare, release

As `nb.manager`, **Close voting**. On the tab **Close & release**:

* *3 ballots = 3 participations. Totals match.*
* the quorum of 50 % is reached.

As `nb.voter1`, My VoteHub → **Results**: nothing yet. Then **Release results** as
`nb.manager`: the results appear in the voter's window.

*Say:* the release is refused until the totals match.

### 8. The results reach another system

As `nb.admin`, Vote Admin → **Webhooks**: the delivery of `results.released` was answered
with a success. Show what arrived at the receiver's address from the first table: the
totals and a signature, and no voter.

*Say:* Notification Manager signs each call with this organization's own secret from
CredStore. Do not say that it goes through the platform's outbound gateway, OAGW: it will,
once OAGW can share a process with License Enforcement
([PG-01](PLATFORM-GAPS.md#pg-01)).

### 9. The product administrator

As `platform.admin`, Product Admin: **Tenants** shows both universities, **Users** and
**Elections** search across them, **Licenses** shows the plans. Search for *faculty
council*.

*Say:* the ballots are not there, for nobody. Every change here asks for a reason and is
listed under **Audit**.

## If there is time

* **Secret ballot**: repeat steps 1 and 2 with *Secret ballot*. The dashboard shows the
  turnout only, and the voter keeps a receipt that does not say what they chose.
* **Sign-up**, with `demo-accounts`: *Create an organization* on the sign-in page; the
  confirmation mail is in Mailpit, <http://localhost:8065>.
* **Kubernetes**: the same scenario on a local cluster, `make kind-up kind-scenario`
  ([chart](../deploy/helm/votehub/README.md)).

## Afterwards

* **Again, with the same data**: use another title. Finished elections stay.
* **From the beginning**: `make demo-switch-clean demo-switch`, or
  `make demo-accounts-clean demo-accounts`. It deletes everything in that demo.

## When something goes wrong

| You see | Do |
|---------|-----|
| The dashboard does not move | The engine may still be stopped from an earlier run: `make demo-switch-engine-start` or `make demo-accounts-engine-start` |
| Webhooks and mails do not arrive after a fresh start | Wait half a minute: Event Broker looks for new organizations every ten seconds or so, then passes everything on |
| The webhook delivery failed | The server was restarted and lost the secret: **Rotate the secret** |
| A user cannot sign in | Too many wrong passwords lock an account for a while; use another student |
| Anything else | `make demo-switch-logs` or `make demo-accounts-logs` |
