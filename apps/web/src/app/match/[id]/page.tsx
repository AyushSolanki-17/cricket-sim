import { MatchDesk } from "@/components/match/match-desk";

export default async function MatchPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  const { id } = await params;
  return <MatchDesk id={id} />;
}
