/** Mock-only shortcut to every state of the Voting panel, for reviewers and demos. */
export const demoLinks: { label: string; to: string }[] = [
  { label: "Ready — secret, single + multiple", to: "/vote/eng-council-2027" },
  { label: "Ready — open, rating", to: "/vote/library-hours" },
  { label: "Already voted", to: "/vote/sustainability" },
  { label: "Not yet open (countdown)", to: "/vote/sports-hall" },
  { label: "Closed, awaiting release", to: "/vote/night-shuttle" },
  { label: "Released, with results", to: "/vote/su-president-2026" },
  { label: "Not eligible", to: "/vote/staff-pension" },
  { label: "Voter limit reached", to: "/vote/robotics-captain" },
  { label: "Another organization's activity", to: "/vote/sg-moot-board" },
  { label: "Sign-in required", to: "/vote/eng-council-2027?signedOut=1" },
]
