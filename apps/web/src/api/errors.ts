/** A problem-details error (RFC 9457), as the canonical errors of the gears return it. */
export class ApiError extends Error {
  readonly status: number
  constructor(status: number, title: string) {
    super(title)
    this.status = status
  }
}
