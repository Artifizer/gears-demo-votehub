import { useQuery } from "@tanstack/react-query"
import { CircleAlert } from "lucide-react"
import { useLocation, useParams, useSearchParams } from "react-router"

import { ballots, isMocked } from "@/api/ballots"
import { Skeleton } from "@/components/ui/skeleton"
import { useSession } from "@/lib/session"
import { tenantById } from "@/api/directory"

import { BallotFlow } from "./ballot-flow"
import { SignInRequired, StateScreen, VotingStateScreen } from "./state-screens"
import { VoteLayout } from "./vote-layout"

/** Voting panel, `/vote/:electionId` (PRD §5.1). */
export function VotePage() {
  const { electionId = "" } = useParams()
  const [params] = useSearchParams()
  const { pathname } = useLocation()
  const { user } = useSession()
  const signedOut = params.get("signedOut") === "1"

  const view = useQuery({
    queryKey: ["vote", user.id, electionId],
    queryFn: () => ballots.view(user.id, electionId),
    enabled: !signedOut,
    // The ballot is a snapshot of the moment it opened; do not refetch under the voter.
    staleTime: Infinity,
  })

  const org = view.data?.election ? tenantById(view.data.election.tenantId)?.name : undefined

  return (
    <VoteLayout org={org} mock={isMocked(electionId)}>
      {signedOut ? (
        <SignInRequired returnTo={pathname} />
      ) : view.isPending ? (
        <div className="space-y-4" aria-busy>
          <Skeleton className="h-28 rounded-xl" />
          <Skeleton className="h-64 rounded-xl" />
        </div>
      ) : view.data?.state === "ready" && view.data.election ? (
        <BallotFlow key={electionId} election={view.data.election} />
      ) : view.data ? (
        <VotingStateScreen view={view.data} />
      ) : (
        <StateScreen icon={<CircleAlert />} tone="danger" title="The ballot could not be loaded">
          <p>{view.error?.message} Try again in a moment.</p>
        </StateScreen>
      )}
    </VoteLayout>
  )
}
