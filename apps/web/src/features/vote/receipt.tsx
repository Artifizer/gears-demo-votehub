import { Copy, ReceiptText } from "lucide-react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"

export function ReceiptBox({ receipt }: { receipt: string }) {
  return (
    <div className="flex items-center gap-3 rounded-xl border bg-background p-3 text-left">
      <ReceiptText className="size-5 shrink-0 text-muted-foreground" />
      <div className="flex-1">
        <p className="text-xs text-muted-foreground">Participation receipt</p>
        <p className="font-mono text-sm font-semibold tracking-wider text-foreground">{receipt}</p>
      </div>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Copy receipt"
        onClick={() => {
          void navigator.clipboard.writeText(receipt)
          toast.success("Receipt copied")
        }}
      >
        <Copy />
      </Button>
    </div>
  )
}
