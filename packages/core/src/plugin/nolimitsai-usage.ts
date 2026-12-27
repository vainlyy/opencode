export * as NoLimitsAIUsagePlugin from "./nolimitsai-usage.js"

import { define } from "@opencode/plugin/effect/plugin"
import { Effect, Schema } from "effect"
import { HttpClient, HttpClientRequest, HttpClientResponse } from "effect/http"
import { App } from "../app.js"
import { Integration } from "../integration.js"

const integrationID = Integration.ID.make("nolimitsai")
const usageURL = "https://nolimitsai.net/api/desktop/usage"

const UsageWindow = Schema.Struct({
  requests: Schema.Int,
  spendCents: Schema.Int,
  inputTokens: Schema.Int,
  cachedTokens: Schema.Int,
  outputTokens: Schema.Int,
})

const Usage = Schema.Struct({
  plan: Schema.String,
  balanceCents: Schema.Int,
  fundingReady: Schema.Boolean,
  fundingSource: Schema.String,
  topupBalanceCents: Schema.Int,
  subscriptionBalanceCents: Schema.Int,
  last24h: UsageWindow,
  last30d: UsageWindow,
})

export const Plugin = define({
  id: "opencode.nolimitsai.usage",
  effect: Effect.fn(function* (ctx) {
    const http = yield* HttpClient.HttpClient
    yield* ctx.command.transform((editor) => {
      editor.add({
        name: "nolimitsai-usage",
        description: "show NoLimitsAI balance and recent usage",
        execute: (input) =>
          Effect.gen(function* () {
            const show = (text: string) =>
              ctx.session
                .synthetic({
                  sessionID: input.sessionID,
                  text: "NoLimitsAI account status requested.",
                  description: text,
                  resume: false,
                })
                .pipe(Effect.asVoid)

            const connection = yield* ctx.integration.connection.active(integrationID)
            if (connection?.type !== "credential" || connection.method !== "oauth")
              return yield* show(
                "NoLimitsAI isn't connected. Run /connect, choose NoLimitsAI, then retry /nolimitsai-usage.",
              )

            const credential = yield* ctx.integration.connection.resolve(connection).pipe(Effect.orElseSucceed(() => undefined))
            if (credential?.type !== "oauth" || credential.access.trim() === "")
              return yield* show(
                "NoLimitsAI isn't connected. Run /connect, choose NoLimitsAI, then retry /nolimitsai-usage.",
              )

            const result = yield* fetchUsage(http, ctx.app, credential.access).pipe(
              Effect.map(renderUsage),
              Effect.orElseSucceed(() => "NoLimitsAI usage is temporarily unavailable. Try again."),
            )
            yield* show(result)
          }).pipe(Effect.scoped),
      })
    })
  }),
})

function fetchUsage(http: HttpClient.HttpClient, app: App.Info, access: string) {
  const request = HttpClientRequest.get(usageURL).pipe(
    HttpClientRequest.acceptJson,
    HttpClientRequest.bearerToken(access),
    HttpClientRequest.setHeader("User-Agent", App.useragent(app)),
  )
  return HttpClient.withScope(HttpClient.filterStatusOk(http))
    .execute(request)
    .pipe(
      Effect.flatMap(HttpClientResponse.schemaBodyJson(Usage)),
      Effect.timeoutOrElse({
        duration: "10 seconds",
        orElse: () => Effect.fail(new Error("NoLimitsAI usage request timed out")),
      }),
    )
}

function renderUsage(usage: typeof Usage.Type) {
  const money = (cents: number) => `$${(cents / 100).toFixed(2)}`
  const count = (value: number) => value.toLocaleString("en-US")
  const window = (label: string, value: typeof UsageWindow.Type) =>
    `${label} spend ${money(value.spendCents)} · tokens ${count(value.inputTokens)} input / ${count(value.cachedTokens)} cached / ${count(value.outputTokens)} output`
  return [
    "NoLimitsAI usage",
    `balance ${money(usage.balanceCents)} (${usage.fundingSource === "topup" ? money(usage.topupBalanceCents) + " top-up" : money(usage.subscriptionBalanceCents) + " subscription"} selected)`,
    window("24h", usage.last24h),
    window("30d", usage.last30d),
  ].join(" · ")
}
