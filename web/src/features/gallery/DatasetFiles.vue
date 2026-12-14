<script setup lang="ts">
// A dataset's files and what was made of it (P4.08a″): each file with its size, to download, but
// the OME-Zarr image, which is a folder; and each artifact with its kind, what it is, what made it,
// and its files. A report made into a page is seen at its own address (P4.10d⁗).
import { useI18n } from 'vue-i18n'
import { filePath } from '../../api/media'
import { bytes } from '../../ui/bytes'
import { stamp } from '../../ui/time'
import { isMap, type Artifact, type Details } from './details'

defineProps<{
  dataset: string
  files: Details['files']
  artifacts: readonly Artifact[]
}>()
const { t } = useI18n()

/** An artifact's files are listed with it. */
const own = (path: string) => !path.startsWith('artifacts/')
const named = (path: string) => path.slice(path.lastIndexOf('/') + 1)
</script>

<template>
  <section class="part">
    <h3>{{ t('dataset.files') }}</h3>
    <ul>
      <li v-for="file in files.filter(({ path }) => own(path))" :key="file.path">
        <template v-if="file.kind === 'ome-zarr'">
          {{ file.path }} <span class="about">{{ t('dataset.folder') }}</span>
        </template>
        <a v-else :href="filePath(dataset, file.path)" :download="named(file.path)">{{
          file.path
        }}</a>
        <span class="about">{{ bytes(file.bytes) }}</span>
      </li>
    </ul>
  </section>
  <section v-if="artifacts.length > 0" class="part" data-artifacts>
    <h3>{{ t('dataset.artifacts') }}</h3>
    <ul>
      <li v-for="{ info, downloads } in artifacts" :key="info.id" :data-artifact="info.id">
        <strong>{{ info.name }}</strong>
        <span v-if="info.frame !== null && info.frame !== undefined" class="about">{{
          t('dataset.ofFrame', { n: info.frame + 1 })
        }}</span>
        <span class="about">{{
          t('dataset.made', {
            kind: t(`dataset.artifactKinds.${info.kind}`),
            maker: info.maker.id,
            version: info.maker.version,
            time: stamp(new Date(info.created)),
          })
        }}</span>
        <a
          v-if="info.kind === 'image' || info.kind === 'pyramid'"
          :href="`#/gallery/${dataset}/view/${info.id}`"
          >{{ t('dataset.viewIt') }}</a
        >
        <a v-if="info.kind === 'volume'" :href="`#/gallery/${dataset}/3d/${info.id}`">{{
          t('dataset.inThreeD')
        }}</a>
        <a v-else-if="isMap(info)" :href="`#/gallery/${dataset}/surface/${info.id}`">{{
          t('dataset.inThreeD')
        }}</a>
        <a
          v-if="info.kind === 'report' && downloads.some((path) => path.endsWith('/report.html'))"
          :href="`#/report/${dataset}/${info.id}`"
          >{{ t('dataset.seeReport') }}</a
        >
        <p v-if="info.summary">{{ info.summary }}</p>
        <ul v-if="info.kind === 'table' || info.kind === 'annotations' || info.kind === 'report'">
          <li v-for="path in downloads" :key="path">
            <a :href="path" :download="named(path)">{{ decodeURIComponent(named(path)) }}</a>
          </li>
        </ul>
      </li>
    </ul>
  </section>
</template>

<style scoped src="./parts.css"></style>
