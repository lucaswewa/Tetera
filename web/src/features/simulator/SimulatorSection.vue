<script setup lang="ts">
// The Simulator section (P4.11b′), shown only when the instrument is simulated: the sample on the
// stage, by its seed, its thickness and its folds, loaded and unloaded; a target, the micrometer or
// the colour chart, put in its place, at a place or under the objective; and the devices' faults,
// injected for trying the app, the camera's stall cleared. What is on the stage is the
// simulation's, observed; no property says which faults are on, so what the stage and the camera
// say is the status', as the app shows it elsewhere. One action at a time; a refusal shows by its
// group, in the server's words. Beside a camera that isn't the simulator's, only the virtual
// stage's faults are offered: the sample, the target and the camera's stall are its camera's
// (P5.03c″).
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act, type ActionPath, type Input } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import Button from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import {
  FAULTS,
  FIRST,
  known,
  loadInput,
  PARTS,
  SEEDS,
  TARGETS,
  targetInput,
  THICKNESS,
  told,
  type Fault,
  type Sample,
  type Target,
  type TargetKind,
} from './simulator'

/** The section's groups, each with its own refusal. */
type Group = 'sample' | 'target' | 'faults'

const { t } = useI18n()
const api = useApi()
const things = useThings()
/** Whether the instrument is simulated: undefined until the Things are read. */
const simulated = computed(() =>
  things.described === undefined ? undefined : things.described['simulation'] !== undefined,
)
const devicesRead = useProperty('simulation', 'devices')
/** The camera's driver, once read. */
const driver = computed(
  () => (devicesRead.state.value?.value as { camera?: string } | undefined)?.camera,
)
/** Whether the camera is the simulator's: taken to be until read otherwise. */
const virtualCamera = computed(() => driver.value === undefined || driver.value === 'virtual')
/** The faults offered: the stage's alone beside a camera that isn't the simulator's. */
const faults = computed(() => FAULTS.filter((f) => virtualCamera.value || !f.startsWith('camera')))
const sampleRead = useProperty('simulation', 'sample')
const targetRead = useProperty('simulation', 'target')
const statusRead = useProperty('status', 'status')
const sample = computed(() => sampleRead.state.value?.value as Sample | null | undefined)
const target = computed(() => targetRead.state.value?.value as Target | null | undefined)

/** The sample's form, from the sample on the stage when it is first read: the descriptions, and
 * so the property, are read by the store as it is followed. */
const seed = ref(FIRST.seed)
const thickness = ref(FIRST.thickness)
const folds = ref(FIRST.folds)
watch(sample, (now, was) => {
  if (was !== undefined || now === undefined || now === null) return
  seed.value = now.seed
  thickness.value = now.thickness
  folds.value = now.folds
})

/** The target's form: which, and its place, none for under the objective. */
const kind = ref<TargetKind>('micrometer')
const x = ref(Number.NaN)
const y = ref(Number.NaN)
const kinds = computed(() =>
  TARGETS.map((one) => ({ value: one, label: t(`simulator.target.kinds.${one}`) })),
)

/** The action asked, while it is. */
const asking = ref<string>()
/** Why each group's last action was refused. */
const refused = ref<Partial<Record<Group, string>>>({})
/** What the faults' last action did, said once done. */
const done = ref<string>()

/** Asks `path` with `input`, as `group`'s; `then` says what it did. */
async function ask<P extends ActionPath>(
  group: Group,
  path: P,
  input: Input<P>,
  then?: string,
): Promise<void> {
  asking.value = path
  refused.value = {}
  done.value = undefined
  try {
    await act(api, path, input)
    done.value = then
  } catch (error) {
    refused.value = { [group]: error instanceof Error ? error.message : String(error) }
  } finally {
    asking.value = undefined
  }
}

const load = () =>
  ask(
    'sample',
    '/simulation/load',
    loadInput({ seed: seed.value, thickness: thickness.value, folds: folds.value }),
  )
const unload = () => ask('sample', '/simulation/unload', null)
const put = () =>
  ask('target', '/simulation/load_target', targetInput(kind.value, x.value, y.value))
const inject = (fault: Fault) =>
  ask(
    'faults',
    '/simulation/inject',
    { imperfection: fault },
    t('simulator.faults.injected', { fault: t(`simulator.faults.names.${fault}`) }),
  )
const clear = () => ask('faults', '/simulation/clear', null, t('simulator.faults.cleared'))

/** What is on the stage, in words. */
const onStage = computed(() => {
  const loaded = target.value
  if (loaded) {
    const [cx, cy] = loaded.centre.map((one) => Math.round(one))
    return t('simulator.sample.target', {
      target: t(`simulator.target.kinds.${loaded.kind}`),
      x: cx,
      y: cy,
    })
  }
  const one = sample.value
  if (one === undefined) return undefined
  if (one === null) return t('simulator.sample.none')
  return t(one.folds ? 'simulator.sample.foldedOne' : 'simulator.sample.one', {
    seed: one.seed,
    thickness: one.thickness,
  })
})

/** What the stage and the camera say in the status, in words. */
const parts = computed(() =>
  PARTS.map((part) => {
    const now = told(statusRead.state.value?.value, part)
    if (now === undefined) return { part, level: undefined, words: t('simulator.unsaid') }
    const level = known(now.level) ? t(`simulator.levels.${now.level}`) : now.level
    const why = now.reasons.join('; ')
    const words = why === '' ? level : t('simulator.saidWhy', { level, why })
    return { part, level: now.level, words }
  }),
)
</script>

<template>
  <div class="simulator" data-simulator>
    <p v-if="simulated === false" class="none" role="status">{{ t('simulator.none') }}</p>
    <template v-else>
      <p v-if="!virtualCamera" class="none" role="status" data-real-camera>
        {{ t('simulator.realCamera', { driver }) }}
      </p>
      <fieldset v-if="virtualCamera" class="group" data-group="sample">
        <legend>{{ t('simulator.sample.title') }}</legend>
        <p v-if="sampleRead.state.value?.unread" class="unread" role="alert">
          {{ t('simulator.unread', { why: sampleRead.state.value.unread }) }}
        </p>
        <p v-else-if="onStage !== undefined" class="on-stage" data-on-stage>{{ onStage }}</p>
        <div class="fields">
          <Field data-field="seed" :label="t('simulator.sample.seed')">
            <NumberField v-model="seed" :min="SEEDS.min" whole />
          </Field>
          <Field
            data-field="thickness"
            :label="t('simulator.sample.thickness')"
            :hint="t('simulator.sample.thicknessHint', THICKNESS)"
          >
            <NumberField
              v-model="thickness"
              :min="THICKNESS.min"
              :max="THICKNESS.max"
              :step="0.5"
            />
          </Field>
          <Field data-field="folds" :label="t('simulator.sample.folds')">
            <Checkbox v-model="folds" />
          </Field>
        </div>
        <div class="buttons">
          <Button
            kind="primary"
            :label="t('simulator.sample.load')"
            :disabled="asking !== undefined"
            @click="load"
          />
          <Button
            :label="t('simulator.sample.unload')"
            :disabled="asking !== undefined || (sample === null && target === null)"
            @click="unload"
          />
        </div>
        <p v-if="refused.sample" class="refused" role="alert">
          {{ t('simulator.refused', { why: refused.sample }) }}
        </p>
      </fieldset>
      <fieldset v-if="virtualCamera" class="group" data-group="target">
        <legend>{{ t('simulator.target.title') }}</legend>
        <p class="hint">{{ t('simulator.target.about') }}</p>
        <div class="fields">
          <Field data-field="kind" :label="t('simulator.target.kind')">
            <Select v-model="kind" :options="kinds" />
          </Field>
          <Field data-field="x" :label="t('simulator.target.x')">
            <NumberField v-model="x" optional :placeholder="t('simulator.target.under')" />
          </Field>
          <Field data-field="y" :label="t('simulator.target.y')">
            <NumberField v-model="y" optional :placeholder="t('simulator.target.under')" />
          </Field>
        </div>
        <div class="buttons">
          <Button
            kind="primary"
            :label="t('simulator.target.load')"
            :disabled="asking !== undefined"
            @click="put"
          />
        </div>
        <p v-if="refused.target" class="refused" role="alert">
          {{ t('simulator.refused', { why: refused.target }) }}
        </p>
      </fieldset>
      <fieldset class="group" data-group="faults">
        <legend>{{ t('simulator.faults.title') }}</legend>
        <dl class="said">
          <div v-for="one in parts" :key="one.part" :data-said="one.part" :data-level="one.level">
            <dt>{{ t(`simulator.parts.${one.part}`) }}</dt>
            <dd>{{ one.words }}</dd>
          </div>
        </dl>
        <ul class="faults">
          <li v-for="fault in faults" :key="fault" :data-fault="fault">
            <div>
              <p class="name">{{ t(`simulator.faults.names.${fault}`) }}</p>
              <p class="hint">{{ t(`simulator.faults.about.${fault}`) }}</p>
            </div>
            <Button
              :label="t('simulator.faults.inject')"
              :aria-label="
                t('simulator.faults.injectOne', { fault: t(`simulator.faults.names.${fault}`) })
              "
              :disabled="asking !== undefined"
              @click="inject(fault)"
            />
          </li>
        </ul>
        <div v-if="virtualCamera" class="buttons">
          <Button
            :label="t('simulator.faults.clear')"
            :disabled="asking !== undefined"
            @click="clear"
          />
          <p class="hint">{{ t('simulator.faults.clearAbout') }}</p>
        </div>
        <p v-if="done" class="done" role="status">{{ done }}</p>
        <p v-if="refused.faults" class="refused" role="alert">
          {{ t('simulator.refused', { why: refused.faults }) }}
        </p>
      </fieldset>
    </template>
  </div>
</template>

<style scoped>
.simulator {
  display: grid;
  gap: var(--space-4);
  max-inline-size: 48rem;
}

.group {
  display: grid;
  gap: var(--space-3);
  margin: 0;
  padding: var(--space-4);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

legend {
  padding: 0 var(--space-1);
  font-weight: var(--weight-semibold);
}

.fields {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr));
  gap: var(--space-3);
  align-items: start;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}

.faults {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.faults li {
  display: flex;
  gap: var(--space-3);
  align-items: center;
  justify-content: space-between;
}

.name {
  margin: 0;
  font-weight: var(--weight-semibold);
}

.said {
  display: grid;
  gap: var(--space-1);
  margin: 0;
}

.said div {
  display: flex;
  gap: var(--space-2);
}

.said dt {
  font-weight: var(--weight-semibold);
}

.said dd {
  margin: 0;
}

.said [data-level='fault'] dd {
  color: var(--danger);
}

.said [data-level='degraded'] dd {
  color: var(--warning);
}

.on-stage,
.done {
  margin: 0;
}

.hint,
.none {
  margin: 0;
  color: var(--text-muted);
}

.unread,
.refused {
  margin: 0;
  color: var(--danger);
}
</style>
