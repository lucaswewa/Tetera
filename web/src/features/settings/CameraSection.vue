<script setup lang="ts">
// The Camera section (P4.11a′): the white balance the live view applies, and what each page's
// live view starts from, its JPEG's quality and its most frames a second. Each page asks for its
// own size and region, so those aren't here. A value is written as it is committed, as the
// Control tab's pane writes, and what is shown is the server's, here or elsewhere set. The
// balance's reset balances it for the light as it is now, the camera's `balance_for_light`; the
// defaults' goes back to the server's own. A refusal shows at the field written, or by the reset,
// in the server's words.
import { computed, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import {
  CHANNELS,
  GAINS,
  QUALITY,
  RATES,
  said,
  shownGain,
  withGain,
  withPart,
  type Balance,
  type PreviewDefaults,
  type PreviewPart,
} from './settings'

/** A group of the section, each with its reset. */
type Group = 'balance' | 'defaults'

const { t } = useI18n()
const api = useApi()
const balance = useProperty('camera', 'white_balance')
const defaults = useProperty('preview', 'defaults')
const gains = computed(() => balance.state.value?.value as Balance | undefined)
const kept = computed(() => defaults.state.value?.value as PreviewDefaults | undefined)

/** The field each group last wrote, where a refusal of the write shows. */
const written = reactive<{ balance?: string; defaults?: string }>({})
/** Why the server refused a group's reset, if it did. */
const refused = reactive<{ balance?: string; defaults?: string }>({})
/** The group whose reset is on its way, if one is. */
const busy = ref<Group>()

function setGain(channel: (typeof CHANNELS)[number], value: number): void {
  const now = gains.value
  if (now === undefined) return
  written.balance = channel
  void balance.write(withGain(now, channel, value))
}

function setPart(part: PreviewPart, value: number): void {
  const now = kept.value
  if (now === undefined) return
  written.defaults = part
  void defaults.write(withPart(now, part, value))
}

/** Group `group` back: the balance for the light, the defaults to the server's. */
async function reset(group: Group): Promise<void> {
  busy.value = group
  refused[group] = undefined
  try {
    if (group === 'balance') await act(api, '/camera/balance_for_light', null)
    else await api.call((signal) => api.fetcher.POST('/preview/defaults/reset', { signal }))
  } catch (error) {
    refused[group] = said(error)
  } finally {
    busy.value = undefined
  }
}

/** The refusal of group `group`'s last write, if field `field` made it. */
function writeRefusal(group: Group, field: string): string | undefined {
  const state = group === 'balance' ? balance.state.value : defaults.state.value
  return written[group] === field ? state?.refusal : undefined
}

/** What a range's hint says. */
const rangeText = (min: number, max: number) => t('settings.camera.range', { min, max })
</script>

<template>
  <section class="camera" aria-labelledby="settings-camera" data-section="camera">
    <h2 id="settings-camera">{{ t('settings.section.camera') }}</h2>
    <p class="about">{{ t('settings.camera.about') }}</p>
    <fieldset class="group" data-group="balance">
      <legend>{{ t('settings.camera.balance') }}</legend>
      <p v-if="balance.state.value?.unread" class="unread" role="alert">
        {{ t('settings.camera.unread', { why: balance.state.value.unread }) }}
      </p>
      <div v-else-if="gains" class="fields">
        <Field
          v-for="channel in CHANNELS"
          :key="channel"
          :data-field="`white_balance.${channel}`"
          :label="t(`settings.camera.channels.${channel}`)"
          :error="writeRefusal('balance', channel)"
        >
          <NumberField
            :model-value="shownGain(gains[channel])"
            :min="GAINS.min"
            :step="0.01"
            @update:model-value="(value: number) => setGain(channel, value)"
          />
        </Field>
      </div>
      <p v-else class="waiting" role="status">{{ t('settings.camera.reading') }}</p>
      <div class="reset">
        <Button
          :label="t('settings.reset')"
          icon="reset"
          :disabled="busy !== undefined || gains === undefined"
          @click="reset('balance')"
        />
        <p class="hint">{{ t('settings.camera.balanceReset') }}</p>
      </div>
      <p v-if="refused.balance" class="refused" role="alert">
        {{ t('settings.camera.refused', { why: refused.balance }) }}
      </p>
    </fieldset>
    <fieldset class="group" data-group="defaults">
      <legend>{{ t('settings.camera.defaults') }}</legend>
      <p v-if="defaults.state.value?.unread" class="unread" role="alert">
        {{ t('settings.camera.unread', { why: defaults.state.value.unread }) }}
      </p>
      <div v-else-if="kept" class="fields">
        <Field
          data-field="quality"
          :label="t('settings.camera.quality')"
          :hint="rangeText(QUALITY.min, QUALITY.max ?? 100)"
          :error="writeRefusal('defaults', 'quality')"
        >
          <NumberField
            :model-value="kept.quality"
            :min="QUALITY.min"
            :max="QUALITY.max"
            whole
            @update:model-value="(value: number) => setPart('quality', value)"
          />
        </Field>
        <Field
          data-field="max_rate"
          :label="t('settings.camera.rate')"
          :hint="t('settings.camera.rateHint', { min: RATES.min, max: RATES.max })"
          :error="writeRefusal('defaults', 'max_rate')"
        >
          <NumberField
            :model-value="kept.max_rate"
            :min="RATES.min"
            :max="RATES.max"
            @update:model-value="(value: number) => setPart('max_rate', value)"
          />
        </Field>
      </div>
      <p v-else class="waiting" role="status">{{ t('settings.camera.reading') }}</p>
      <div class="reset">
        <Button
          :label="t('settings.reset')"
          icon="reset"
          :disabled="busy !== undefined || kept === undefined"
          @click="reset('defaults')"
        />
        <p class="hint">{{ t('settings.camera.defaultsReset') }}</p>
      </div>
      <p v-if="refused.defaults" class="refused" role="alert">
        {{ t('settings.camera.refused', { why: refused.defaults }) }}
      </p>
    </fieldset>
  </section>
</template>

<style scoped>
.camera {
  display: grid;
  gap: var(--space-4);
  max-inline-size: 48rem;
}

h2 {
  font-size: var(--font-size-title);
}

.about,
.hint {
  margin: 0;
  color: var(--text-muted);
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
}

.reset {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}

.waiting {
  margin: 0;
  color: var(--text-muted);
}

.unread,
.refused {
  margin: 0;
  color: var(--danger);
}
</style>
