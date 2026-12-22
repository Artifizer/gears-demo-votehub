// Sign-up calls of vh-onboarding; the only API used without a signed-in user.

import { accessToken } from "@/auth/auth"

import { call, client, type Schemas } from "./client"

export const getSignupConfig = () => call(client.GET("/onboarding/v1/config"))

export const signUp = (body: Schemas["NewSignup"]) => call(client.POST("/onboarding/v1/signups", { body }))

/** Creates the organization of a user who came from a social provider. */
export async function signUpSocial(organization: string) {
  const token = await accessToken()
  return call(client.POST("/onboarding/v1/signups/social", { body: { token: token ?? "", organization } }))
}
