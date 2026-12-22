// The only way to the mocks. A build without a mocked gear does not contain them: the
// bundler drops the import. `npm run check` refuses imports of src/mocks anywhere else.

export const mocks = __MOCKS__ ? await import("@/mocks") : undefined

/** The mocks, where a gear is known to be mocked. */
export function mocked(): NonNullable<typeof mocks> {
  if (!mocks) throw new Error("This build has no mocks")
  return mocks
}
