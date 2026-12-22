import { CalendarClock, Copy, Eye, MoreHorizontal, Pencil, Play, Send, Square, Undo2 } from "lucide-react"
import { useState } from "react"
import { Link, useNavigate } from "react-router"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { number } from "@/lib/format"
import { adminApi } from "@/api/admin"
import { isLive, isMock } from "@/api/mode"
import { type ElectionAction } from "@/mocks/admin-api"
import type { Election } from "@/mocks/types"

import { useAdminContext, useAdminMutation } from "../common"

const CONFIRM: Partial<Record<ElectionAction, { title: string; body: (e: Election) => string; cta: string }>> = {
  open: {
    title: "Open voting now?",
    body: (e) => `The eligibility snapshot is frozen at opening: ${e.eligibleCount ? `${number(e.eligibleCount)} ` : "the "}members of the selected groups can vote. Group changes after this do not affect the activity.`,
    cta: "Open voting",
  },
  close: {
    title: "Close voting?",
    body: () => "No more ballots are accepted. The Results Engine then reconciles the totals against the participations.",
    cta: "Close voting",
  },
  release: {
    title: "Release the results?",
    body: () => `Voters see the results in VoteHub${isMock("elections") || isLive("notifications") ? " and the results.released event goes to your webhooks" : ""}. This cannot be undone.`,
    cta: "Release results",
  },
}

/** Real results are released with the real Results Engine, which has to count them first. */
const canRelease = isMock("elections") || isLive("results")

const LABEL: Record<ElectionAction, string> = {
  open: "Opened",
  close: "Closed",
  release: "Results released",
  duplicate: "Duplicated",
  schedule: "Scheduled",
  unschedule: "Back to draft",
}

export function useElectionAction() {
  const { user } = useAdminContext()
  return useAdminMutation(
    ({ id, action }: { id: string; action: ElectionAction }) => adminApi.transition(user.id, id, action).then((e) => ({ e, action })),
    ({ e, action }) => `${LABEL[action]}: ${e.title}`,
  )
}

/** The next lifecycle step for an election, as a primary button with confirmation. */
export function PrimaryElectionAction({ election: e }: { election: Election }) {
  const { canManageElections } = useAdminContext()
  const [pending, setPending] = useState<ElectionAction>()
  const run = useElectionAction()
  if (!canManageElections) return null
  const next: { action: ElectionAction; label: string; icon: React.ReactNode } | undefined =
    e.status === "draft" || e.status === "scheduled"
      ? { action: "open", label: "Open voting", icon: <Play /> }
      : e.status === "open"
        ? { action: "close", label: "Close voting", icon: <Square /> }
        : e.status === "closed" && canRelease
          ? { action: "release", label: "Release results", icon: <Send /> }
          : undefined
  if (!next) return null
  return (
    <>
      <Button onClick={() => setPending(next.action)} disabled={run.isPending}>
        {next.icon}
        {next.label}
      </Button>
      <ConfirmAction election={e} action={pending} onClose={() => setPending(undefined)} onConfirm={(a) => run.mutate({ id: e.id, action: a })} />
    </>
  )
}

export function ElectionRowMenu({ election: e }: { election: Election }) {
  const { canManageElections } = useAdminContext()
  const [pending, setPending] = useState<ElectionAction>()
  const run = useElectionAction()
  const navigate = useNavigate()
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon-sm" aria-label={`Actions for ${e.title}`}>
            <MoreHorizontal />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-44">
          <DropdownMenuItem asChild>
            <Link to={`/admin/elections/${e.id}`}>
              <Eye /> View
            </Link>
          </DropdownMenuItem>
          {canManageElections && (
            <>
              {e.status === "draft" && (
                <DropdownMenuItem asChild>
                  <Link to={`/admin/elections/${e.id}/edit`}>
                    <Pencil /> Edit
                  </Link>
                </DropdownMenuItem>
              )}
              <DropdownMenuSeparator />
              {e.status === "draft" && (
                <DropdownMenuItem onSelect={() => run.mutate({ id: e.id, action: "schedule" })}>
                  <CalendarClock /> Schedule
                </DropdownMenuItem>
              )}
              {e.status === "scheduled" && (
                <DropdownMenuItem onSelect={() => run.mutate({ id: e.id, action: "unschedule" })}>
                  <Undo2 /> Back to draft
                </DropdownMenuItem>
              )}
              {(e.status === "draft" || e.status === "scheduled") && (
                <DropdownMenuItem onSelect={() => setPending("open")}>
                  <Play /> Open now
                </DropdownMenuItem>
              )}
              {e.status === "open" && (
                <DropdownMenuItem onSelect={() => setPending("close")}>
                  <Square /> Close
                </DropdownMenuItem>
              )}
              {e.status === "closed" && canRelease && (
                <DropdownMenuItem onSelect={() => setPending("release")}>
                  <Send /> Release results
                </DropdownMenuItem>
              )}
              <DropdownMenuItem
                onSelect={() =>
                  run.mutate({ id: e.id, action: "duplicate" }, { onSuccess: ({ e: copy }) => navigate(`/admin/elections/${copy.id}/edit`) })
                }
              >
                <Copy /> Duplicate
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <ConfirmAction election={e} action={pending} onClose={() => setPending(undefined)} onConfirm={(a) => run.mutate({ id: e.id, action: a })} />
    </>
  )
}

function ConfirmAction({
  election,
  action,
  onClose,
  onConfirm,
}: {
  election: Election
  action?: ElectionAction
  onClose: () => void
  onConfirm: (a: ElectionAction) => void
}) {
  const c = action ? CONFIRM[action] : undefined
  return (
    <AlertDialog open={!!c} onOpenChange={(o) => !o && onClose()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{c?.title}</AlertDialogTitle>
          <AlertDialogDescription>{c?.body(election)}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            onClick={() => {
              if (action) onConfirm(action)
              onClose()
            }}
          >
            {c?.cta}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
