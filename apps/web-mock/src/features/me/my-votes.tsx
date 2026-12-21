import { Copy, Lock, ReceiptText, Star, Vote } from "lucide-react"
import { toast } from "sonner"

import { EmptyState, PageHeader } from "@/components/common/page-header"
import { Button } from "@/components/ui/button"
import { Card } from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { SecrecyBadge, StatusBadge } from "@/features/elections/election-meta"
import { dateTime, relativeTime } from "@/lib/format"
import { tenantById } from "@/mocks/api"
import type { Election, Participation } from "@/mocks/types"

import { useMyElections, useMyParticipations } from "./queries"

export function MyVotesPage() {
  const participations = useMyParticipations()
  const elections = useMyElections()
  const byId = new Map(elections.data?.map((e) => [e.id, e]))
  const rows = (participations.data ?? []).flatMap((p) => {
    const e = byId.get(p.electionId)
    return e ? [{ p, e }] : []
  })

  return (
    <div className="space-y-6">
      <PageHeader
        title="My votes"
        description="Every election you took part in. For open ballots you can see your answers; for secret ballots only your receipt exists."
        mock
      />
      {participations.isPending || elections.isPending ? (
        <Skeleton className="h-72 rounded-xl" />
      ) : rows.length === 0 ? (
        <EmptyState icon={<Vote className="size-5" />} title="No votes yet">
          Once you vote, your participation and receipt show up here.
        </EmptyState>
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-6">Election</TableHead>
                <TableHead className="hidden md:table-cell">Voted</TableHead>
                <TableHead>Status</TableHead>
                <TableHead className="pr-6 text-right">Ballot</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map(({ p, e }) => (
                <TableRow key={p.electionId}>
                  <TableCell className="py-3 pl-6">
                    <p className="font-medium">{e.title}</p>
                    <p className="text-xs text-muted-foreground">{tenantById(e.tenantId)?.name}</p>
                  </TableCell>
                  <TableCell className="hidden text-muted-foreground md:table-cell">
                    <span title={dateTime(p.votedAt)}>{relativeTime(p.votedAt)}</span>
                  </TableCell>
                  <TableCell>
                    <StatusBadge status={e.status} />
                  </TableCell>
                  <TableCell className="pr-6 text-right">
                    <BallotDialog election={e} participation={p} />
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
    </div>
  )
}

function BallotDialog({ election: e, participation: p }: { election: Election; participation: Participation }) {
  return (
    <Dialog>
      <DialogTrigger asChild>
        <Button variant="outline" size="sm">
          {e.secrecy === "secret" ? <ReceiptText /> : <Vote />}
          {e.secrecy === "secret" ? "Receipt" : "My answers"}
        </Button>
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{e.title}</DialogTitle>
          <DialogDescription>Voted {dateTime(p.votedAt)}</DialogDescription>
        </DialogHeader>
        <div className="flex gap-2">
          <SecrecyBadge secrecy={e.secrecy} />
        </div>

        {e.secrecy === "secret" ? (
          <div className="flex items-start gap-3 rounded-lg border bg-muted/40 p-4 text-sm">
            <Lock className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
            <p className="text-muted-foreground">
              This was a secret ballot. VoteHub recorded that you took part, but your choices are not linked to you and
              cannot be shown — not even to you.
            </p>
          </div>
        ) : (
          <div className="space-y-4">
            {e.questions.map((q) => {
              const answer = p.answers?.[q.id]
              return (
                <div key={q.id} className="space-y-2">
                  <p className="text-sm font-medium">{q.title}</p>
                  {Array.isArray(answer) ? (
                    <ul className="flex flex-wrap gap-1.5">
                      {answer.map((id) => (
                        <li key={id} className="rounded-md bg-primary/10 px-2 py-1 text-xs font-medium text-primary">
                          {q.options.find((o) => o.id === id)?.label}
                        </li>
                      ))}
                    </ul>
                  ) : answer ? (
                    <ul className="space-y-1.5">
                      {q.options.map((o) => (
                        <li key={o.id} className="flex items-center justify-between text-sm">
                          <span>{o.label}</span>
                          <Stars value={answer[o.id] ?? 0} max={q.scale ?? 5} />
                        </li>
                      ))}
                    </ul>
                  ) : null}
                </div>
              )
            })}
          </div>
        )}

        <div className="flex items-center justify-between rounded-lg border p-3">
          <div>
            <p className="text-xs text-muted-foreground">Participation receipt</p>
            <p className="font-mono text-sm font-medium tracking-wide">{p.receipt}</p>
          </div>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Copy receipt"
            onClick={() => {
              void navigator.clipboard.writeText(p.receipt)
              toast.success("Receipt copied")
            }}
          >
            <Copy />
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

function Stars({ value, max }: { value: number; max: number }) {
  return (
    <span className="flex gap-0.5" aria-label={`${value} of ${max}`}>
      {Array.from({ length: max }, (_, i) => (
        <Star
          key={i}
          className={i < value ? "size-3.5 fill-chart-3 text-chart-3" : "size-3.5 text-muted-foreground/30"}
        />
      ))}
    </span>
  )
}
