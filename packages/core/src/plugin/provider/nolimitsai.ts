import type { IntegrationOAuthMethodRegistration } from "@opencode/plugin/effect/integration"
import { Money } from "@opencode/schema/money"
import { define } from "@opencode/plugin/effect/plugin"
import { createHash, randomBytes } from "node:crypto"
import { Clock, Effect, Option, Schema } from "effect"
import { App } from "../../app.js"
import { Credential } from "../../credential.js"
import { Integration } from "../../integration.js"
import { Model } from "../../model.js"
import { Provider } from "../../provider.js"

const origin = "https://nolimitsai.net"
const startURL = `${origin}/api/desktop/pairing/start`
const exchangeURL = `${origin}/api/desktop/pairing/exchange`
const maxLifetimeSeconds = 10 * 60
const integrationID = Integration.ID.make("nolimitsai")
const methodID = Integration.MethodID.make("device")
const providerID = Provider.ID.make("nolimitsai")
const modelPackage = "@opencode/ai/providers/openai-compatible"

const Start = Schema.Struct({
  code: Schema.String.check(Schema.isPattern(/^[A-HJKMNP-Z2-9]{8}$/)),
  verification_uri: Schema.NonEmptyString,
  expires_in: Schema.Number.check(Schema.isGreaterThan(0)),
  interval: Schema.Number.check(Schema.isGreaterThan(0)),
})
const Pending = Schema.Struct({
  status: Schema.Literal("authorization_pending"),
  interval: Schema.optional(Schema.Number),
})
const Approved = Schema.Struct({
  status: Schema.Literal("approved"),
  key: Schema.String.check(Schema.isPattern(/^sk-nl-[A-Za-z0-9_-]{48}$/)),
})
const Exchange = Schema.Union([Pending, Approved])
const ErrorBody = Schema.Struct({ code: Schema.optional(Schema.String) })
const decodeStart = Schema.decodeUnknownOption(Schema.fromJsonString(Start))
const decodeExchange = Schema.decodeUnknownOption(Schema.fromJsonString(Exchange))
const decodeError = Schema.decodeUnknownOption(Schema.fromJsonString(ErrorBody))

class TransportError extends Error {
  constructor() {
    super("Could not reach NoLimitsAI. Check your connection and try again.")
    this.name = "NoLimitsAI.TransportError"
  }
}

const seeded = [
  { id: "gpt-6.3-astra", name: "GPT-6.3 Astra", context: 1_050_000, price: 0.975, cached: 0.09 },
  { id: "claude-opus-5-5", name: "Claude Opus 5.5", context: 400_000, price: 1.05, cached: 0.105 },
  { id: "claude-opus-5-5-max", name: "Claude Opus 5.5 Max", context: 128_000, price: 1.2, cached: 0.105 },
  { id: "glm-5.3-abliterated", name: "GLM-5.3 Abliterated", context: 1_000_000, price: 1.2, cached: 0.375 },
] as const

const oauth = (app: App.Info) =>
  ({
    integrationID,
    method: {
      id: methodID,
      type: "oauth",
      label: "Sign in with NoLimitsAI",
    },
    authorize: () => authorize(app),
  }) satisfies IntegrationOAuthMethodRegistration

export const NoLimitsAIPlugin = define({
  id: "opencode.provider.nolimitsai",
  effect: Effect.fn(function* (ctx) {
    yield* ctx.integration.transform((editor) => {
      editor.update(integrationID, (integration) => {
        integration.name = "NoLimitsAI"
      })
      editor.method.update(oauth(ctx.app))
    })
    yield* ctx.provider.transform((editor) => {
      editor.update(providerID, (provider) => {
        provider.name = "NoLimitsAI"
        provider.integrationID = integrationID
        provider.package = modelPackage
        provider.settings = {
          ...provider.settings,
          baseURL: `${origin}/v1`,
          provider: providerID,
        }
      })
      editor.models.set(
        providerID,
        seeded.map((item) => ({
          ...Model.Info.default(providerID, Model.ID.make(item.id)),
          name: item.name,
          limit: { context: item.context, output: 32_768 },
          capabilities: { tools: true, input: ["text"], output: ["text"] },
          cost: [{
            input: Money.USDPerMillionTokens.make(item.price),
            output: Money.USDPerMillionTokens.make(item.price),
            cache: { read: Money.USDPerMillionTokens.make(item.cached), write: Money.USDPerMillionTokens.zero },
          }],
        })),
      )
    })
    yield* ctx.model.transform((editor) => {
      if (!editor.default.get() && editor.get(providerID, seeded[0].id)) editor.default.set(providerID, seeded[0].id)
    })
  }),
})

function authorize(app: App.Info) {
  return Effect.gen(function* () {
    const verifier = randomBytes(32).toString("base64url")
    const challenge = createHash("sha256").update(verifier).digest("hex")
    const started = yield* Clock.currentTimeMillis
    const response = yield* send(startURL, app, { challenge })
    if (response.status === 429)
      return yield* Effect.fail(new Error("NoLimitsAI received too many pairing attempts. Wait a moment and try again."))
    if (!response.ok)
      return yield* Effect.fail(new Error(`NoLimitsAI pairing could not start (HTTP ${response.status}). Try again.`))

    const value = Option.getOrUndefined(decodeStart(yield* readBody(response)))
    if (!value) return yield* Effect.fail(new Error("NoLimitsAI returned an invalid pairing response. Try again."))
    const url = yield* verificationURL(value.verification_uri, value.code)
    const expiresAt = started + Math.min(value.expires_in, maxLifetimeSeconds) * 1000
    return {
      mode: "auto" as const,
      url,
      instructions: `Pairing code: ${value.code}`,
      notice: "Approve only when the code matches the one on nolimitsai.net. This device will use your account's wallet for model requests.",
      expiresAt,
      callback: poll(app, value.code, verifier, expiresAt, value.interval * 1000),
    }
  })
}

function poll(app: App.Info, code: string, verifier: string, expiresAt: number, interval: number) {
  const loop = (wait: number): Effect.Effect<Credential.OAuth, unknown> =>
    Effect.gen(function* () {
      const remaining = expiresAt - (yield* Clock.currentTimeMillis)
      if (remaining <= 0) return yield* Effect.fail(new Error("NoLimitsAI pairing expired. Start pairing again."))
      yield* Effect.sleep(Math.min(Math.max(5_000, wait), remaining))
      if ((yield* Clock.currentTimeMillis) >= expiresAt)
        return yield* Effect.fail(new Error("NoLimitsAI pairing expired. Start pairing again."))

      const response = yield* send(exchangeURL, app, { code, verifier }, expiresAt - (yield* Clock.currentTimeMillis)).pipe(
        Effect.catchIf(
          (error) => error instanceof TransportError,
          () => Effect.succeed(undefined),
        ),
      )
      if (!response) return yield* loop(wait)
      if (response.status === 429 || (response.status >= 500 && response.status <= 599)) {
        const retryAfter = retryDelay(response, yield* Clock.currentTimeMillis)
        return yield* loop(retryAfter ?? wait)
      }
      if (response.status === 400) {
        const error = Option.getOrUndefined(decodeError(yield* readBody(response)))
        if (error?.code === "PAIRING_CANCELLED")
          return yield* Effect.fail(new Error("NoLimitsAI pairing was cancelled. Start pairing again."))
        if (error?.code === "CODE_ALREADY_REDEEMED")
          return yield* Effect.fail(new Error("NoLimitsAI pairing was already used. Start pairing again."))
        return yield* Effect.fail(new Error("NoLimitsAI pairing expired or is invalid. Start pairing again."))
      }
      if (response.status === 409)
        return yield* Effect.fail(new Error("All five keys are in use. Revoke an unused key in Dashboard > API, then sign in again."))
      if (!response.ok)
        return yield* Effect.fail(new Error(`NoLimitsAI pairing failed (HTTP ${response.status}). Try again.`))

      const result = Option.getOrUndefined(decodeExchange(yield* readBody(response)))
      if (!result) return yield* Effect.fail(new Error("NoLimitsAI returned an invalid pairing response. Try again."))
      if ("key" in result)
        return Credential.OAuth.make({ type: "oauth", methodID, access: result.key, refresh: "", expires: 0 })
      return yield* loop(
        typeof result.interval === "number" && Number.isFinite(result.interval) && result.interval > 0
          ? result.interval * 1000
          : wait,
      )
    })
  return loop(interval)
}

function verificationURL(input: string, code: string) {
  return Effect.try({
    try: () => {
      const url = new URL(input, origin)
      if (url.href !== `${origin}/desktop/authorize?code=${code}`) throw new Error()
      return url.href
    },
    catch: () => new Error("NoLimitsAI returned an invalid verification URL."),
  })
}

function send(url: string, app: App.Info, body: Record<string, string>, remaining = 12_000) {
  return Effect.tryPromise({
    try: (signal) =>
      fetch(url, {
        method: "POST",
        headers: {
          Accept: "application/json",
          "Content-Type": "application/json",
          "User-Agent": App.useragent(app),
        },
        body: JSON.stringify(body),
        redirect: "manual",
        signal: AbortSignal.any([signal, AbortSignal.timeout(Math.max(1, Math.floor(Math.min(12_000, remaining))))]),
      }),
    catch: (cause) => (cause instanceof Error && cause.name === "AbortError" ? cause : new TransportError()),
  })
}

function retryDelay(response: Response, now: number) {
  const value = response.headers.get("retry-after")
  if (!value) return undefined
  const seconds = Number(value)
  if (Number.isFinite(seconds) && seconds >= 0) return seconds * 1000
  const date = Date.parse(value)
  return Number.isFinite(date) ? Math.max(0, date - now) : undefined
}

function readBody(response: Response) {
  return Effect.tryPromise({
    try: () => response.text(),
    catch: () => new Error("NoLimitsAI returned an unreadable response."),
  })
}
