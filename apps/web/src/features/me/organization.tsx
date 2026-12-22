import { Building2, ChevronRight, GitBranch, ShieldCheck, UsersRound } from "lucide-react"

import { isMock } from "@/api/mode"
import { PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { number } from "@/lib/format"
import { ROLE_LABELS, useSession } from "@/lib/session"
import { groupById, tenantById, tenantPath } from "@/api/directory"

import { useMyGroups } from "./queries"

const ROLE_HINTS: Record<string, string> = {
  voter: "Vote in what is sent to your groups",
  election_manager: "Build, open, close and release activities",
  tenant_admin: "Manage units, users, groups, roles and the plan",
  observer: "Follow activities and live turnout",
  auditor: "Read audit records and webhook deliveries",
  product_admin: "Operate every tenant from Product Admin",
  product_support: "Read-only access to Product Admin",
}

export function OrganizationPage() {
  const { user } = useSession()
  const groups = useMyGroups()
  const path = tenantPath(user.tenantId).filter((t) => t.kind !== "root")

  return (
    <div className="space-y-6">
      <PageHeader title="Organization & roles" description="Where you belong, what you can do there, and the groups you are in." />

      <Card>
        <CardHeader>
          <CardTitle className="text-base">My organization</CardTitle>
          <CardDescription>Roles granted at an organization also apply in its units.</CardDescription>
        </CardHeader>
        <CardContent>
          <ol className="flex flex-wrap items-center gap-2">
            {(path.length ? path : tenantPath(user.tenantId)).map((t, i, all) => (
              <li key={t.id} className="flex items-center gap-2">
                <span
                  className={
                    i === all.length - 1
                      ? "flex items-center gap-2 rounded-lg border border-primary/30 bg-primary/5 px-3 py-2 text-sm font-medium"
                      : "flex items-center gap-2 rounded-lg border px-3 py-2 text-sm text-muted-foreground"
                  }
                >
                  {t.kind === "unit" ? <GitBranch className="size-4" /> : <Building2 className="size-4" />}
                  {t.name}
                  <Badge variant="secondary" className="ml-1 capitalize">
                    {t.kind}
                  </Badge>
                </span>
                {i < all.length - 1 && <ChevronRight className="size-4 text-muted-foreground" />}
              </li>
            ))}
          </ol>
        </CardContent>
      </Card>

      <Card className="overflow-hidden pb-0">
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldCheck className="size-4 text-primary" />
            My roles
          </CardTitle>
          <CardDescription>Assigned to you directly or through a group.</CardDescription>
        </CardHeader>
        <Table>
          <TableHeader className="bg-muted/40">
            <TableRow>
              <TableHead className="pl-6">Role</TableHead>
              <TableHead>Where</TableHead>
              {isMock("access") && <TableHead className="pr-6">Granted</TableHead>}
            </TableRow>
          </TableHeader>
          <TableBody>
            {user.roles.map((r, i) => (
              <TableRow key={i}>
                <TableCell className="py-3 pl-6">
                  <p className="font-medium">{ROLE_LABELS[r.role]}</p>
                  <p className="text-xs text-muted-foreground">{ROLE_HINTS[r.role]}</p>
                  {r.collections && (
                    <div className="mt-1.5 flex flex-wrap gap-1">
                      {r.collections.map((c) => (
                        <Badge key={c} variant="outline" className="text-[11px]">
                          {c}
                        </Badge>
                      ))}
                    </div>
                  )}
                </TableCell>
                <TableCell>{tenantById(r.tenantId)?.name}</TableCell>
                {isMock("access") && <TableCell className="pr-6">
                  {r.viaGroupId ? (
                    <span className="flex items-center gap-1.5 text-muted-foreground">
                      <UsersRound className="size-3.5" />
                      via {groupById(r.viaGroupId)?.name}
                    </span>
                  ) : (
                    <span className="text-muted-foreground">Directly</span>
                  )}
                </TableCell>}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <UsersRound className="size-4 text-primary" />
            My groups
          </CardTitle>
          <CardDescription>Elections, polls and surveys are sent to groups; membership decides what you can vote in.</CardDescription>
        </CardHeader>
        <CardContent className="grid gap-3 sm:grid-cols-2">
          {groups.data?.map((g) => (
            <div key={g.id} className="flex items-center gap-3 rounded-lg border p-3">
              <span className="flex size-9 items-center justify-center rounded-lg bg-muted">
                <UsersRound className="size-4 text-muted-foreground" />
              </span>
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{g.name}</p>
                <p className="text-xs text-muted-foreground">
                  {tenantById(g.tenantId)?.name} {g.memberCount > 0 && ` · ${number(g.memberCount)} members`}
                </p>
              </div>
              {g.parentId && (
                <Badge variant="outline" className="text-[11px] text-muted-foreground">
                  in {groupById(g.parentId)?.name}
                </Badge>
              )}
            </div>
          ))}
          {user.groupIds.length === 0 && <p className="text-sm text-muted-foreground">You are not in any group.</p>}
        </CardContent>
      </Card>
    </div>
  )
}
