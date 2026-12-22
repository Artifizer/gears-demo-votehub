import { Navigate, createBrowserRouter } from "react-router"

import { HAS_AUDIT } from "@/api/mode"
import { AppShell } from "@/components/layout/app-shell"
import { AdminOverviewPage } from "@/features/admin/overview"
import { ElectionBuilderPage } from "@/features/admin/elections/election-builder"
import { ElectionDetailPage } from "@/features/admin/elections/election-detail"
import { ElectionsListPage } from "@/features/admin/elections/elections-list"
import { CollectionsPage } from "@/features/admin/org/collections"
import { UnitsPage } from "@/features/admin/org/units"
import { GroupsPage } from "@/features/admin/org/groups"
import { RolesPage } from "@/features/admin/org/roles"
import { UsersPage } from "@/features/admin/org/users"
import { AuditPage } from "@/features/admin/settings/audit"
import { LicensePage } from "@/features/admin/settings/license"
import { WebhooksPage } from "@/features/admin/settings/webhooks"
import { RequireRole } from "@/features/admin/require-role"
import { GuidePage } from "@/features/guide/guide-page"
import { ProductAuditPage } from "@/features/product/audit"
import { ProductOverviewPage } from "@/features/product/overview"
import { ResourceDetailPage } from "@/features/product/resource-detail"
import { ResourceListPage } from "@/features/product/resource-list"
import { ForYouPage } from "@/features/me/for-you"
import { MyVotesPage } from "@/features/me/my-votes"
import { OrganizationPage } from "@/features/me/organization"
import { ProfilePage } from "@/features/me/profile"
import { ResultsPage } from "@/features/me/results"
import { VotePage } from "@/features/vote/vote-page"
import { AuthCallbackPage } from "@/features/auth/callback"
import { RequireSession } from "@/features/auth/require-session"
import { SignInPage } from "@/features/auth/sign-in"
import { SignUpPage } from "@/features/auth/sign-up"
import { NewOrganizationPage } from "@/features/auth/new-organization"
import { homePath, useSession } from "@/lib/session"

function Home() {
  return <Navigate to={homePath(useSession())} replace />
}

export const router = createBrowserRouter([
  { path: "/sign-in", element: <SignInPage /> },
  { path: "/sign-up", element: <SignUpPage /> },
  { path: "/sign-up/organization", element: <NewOrganizationPage /> },
  { path: "/auth/callback", element: <AuthCallbackPage /> },
  {
    element: <RequireSession />,
    children: [
      { path: "/", element: <Home /> },
      {
        path: "/me",
        element: <AppShell panel="me" />,
        children: [
          { index: true, element: <ForYouPage /> },
          { path: "votes", element: <MyVotesPage /> },
          { path: "results", element: <ResultsPage /> },
          { path: "organization", element: <OrganizationPage /> },
          { path: "profile", element: <ProfilePage /> },
        ],
      },
      { path: "/vote/:electionId", element: <VotePage /> },
      {
        path: "/admin",
        element: <AppShell panel="admin" />,
        children: [
          { index: true, element: <AdminOverviewPage /> },
          { path: "elections", element: <ElectionsListPage /> },
          { path: "elections/new", element: <RequireRole roles={["tenant_admin", "election_manager"]}><ElectionBuilderPage /></RequireRole> },
          { path: "elections/:electionId", element: <ElectionDetailPage /> },
          { path: "elections/:electionId/edit", element: <RequireRole roles={["tenant_admin", "election_manager"]}><ElectionBuilderPage /></RequireRole> },
          { path: "collections", element: <RequireRole roles={["tenant_admin"]}><CollectionsPage /></RequireRole> },
          { path: "users", element: <RequireRole roles={["tenant_admin"]}><UsersPage /></RequireRole> },
          { path: "groups", element: <RequireRole roles={["tenant_admin"]}><GroupsPage /></RequireRole> },
          { path: "units", element: <RequireRole roles={["tenant_admin"]}><UnitsPage /></RequireRole> },
          { path: "roles", element: <RequireRole roles={["tenant_admin"]}><RolesPage /></RequireRole> },
          { path: "license", element: <RequireRole roles={["tenant_admin"]}><LicensePage /></RequireRole> },
          { path: "webhooks", element: <RequireRole roles={["tenant_admin", "auditor"]}><WebhooksPage /></RequireRole> },
          ...(HAS_AUDIT ? [{ path: "audit", element: <RequireRole roles={["tenant_admin", "auditor"]}><AuditPage /></RequireRole> }] : []),
          { path: "guide", element: <GuidePage panel="admin" /> },
          { path: "*", element: <Navigate to="/admin" replace /> },
        ],
      },
      {
        path: "/product",
        element: <AppShell panel="product" />,
        children: [
          { index: true, element: <ProductOverviewPage /> },
          { path: "audit", element: <ProductAuditPage /> },
          { path: "guide", element: <GuidePage panel="product" /> },
          { path: ":resource", element: <ResourceListPage /> },
          { path: ":resource/:id", element: <ResourceDetailPage /> },
          { path: "*", element: <Navigate to="/product" replace /> },
        ],
      },
      { path: "*", element: <Home /> },
    ],
  },
])
