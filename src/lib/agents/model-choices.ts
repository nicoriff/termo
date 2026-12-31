import type { ModelOption } from "$lib/core/agents-client";
import type { MessageKey } from "$lib/i18n/translate";

export interface ModelChoice {
  value: string;
  label: string;
  title?: string;
  group?: string;
}

/** What a model's combo offers: the engine's default, the ones its CLI puts
 * first and, under a heading, the others. The one set stays, listed or not. */
export function modelChoices(
  models: ModelOption[] | undefined,
  value: string,
  translate: (key: MessageKey, params?: Record<string, string>) => string,
  defaultLabel?: string,
): ModelChoice[] {
  const list = models ?? [];
  const choice = (model: ModelOption, group?: string): ModelChoice => ({
    value: model.id,
    label: model.note ? `${model.name} · ${model.note}` : model.name,
    title: model.description || undefined,
    group,
  });
  const others = translate("agents.wizard.engine.modelOthers");
  return [
    { value: "", label: defaultLabel ?? translate("agents.wizard.defaultModel"), title: translate("agents.wizard.engine.modelDefault") },
    ...(value && !list.some((model) => model.id === value)
      ? [{ value, label: translate("agents.wizard.engine.modelUnlisted", { model: value }) }]
      : []),
    ...list.filter((model) => model.main).map((model) => choice(model)),
    ...list.filter((model) => !model.main).map((model) => choice(model, others)),
  ];
}
