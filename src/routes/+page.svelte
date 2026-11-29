<script lang="ts">
  import { onMount } from "svelte";
  import {
    getSettings,
    getStatus,
    onSettingsChanged,
    onStatusChanged,
  } from "$lib/api";
  import type { Settings, Status } from "$lib/types";
  import type { UnlistenFn } from "@tauri-apps/api/event";

  let settings = $state<Settings | null>(null);
  let status = $state<Status | null>(null);
  let errorMessage = $state<string | null>(null);

  onMount(() => {
    let active = true;
    let unlistenSettings: UnlistenFn | undefined;
    let unlistenStatus: UnlistenFn | undefined;

    async function hydrate() {
      try {
        unlistenSettings = await onSettingsChanged((value) => {
          settings = value;
        });
        unlistenStatus = await onStatusChanged((value) => {
          status = value;
        });

        const [loadedSettings, loadedStatus] = await Promise.all([
          getSettings(),
          getStatus(),
        ]);
        if (active) {
          settings = loadedSettings;
          status = loadedStatus;
        }
      } catch (error: unknown) {
        if (active) {
          errorMessage = error instanceof Error ? error.message : String(error);
        }
        unlistenSettings?.();
        unlistenStatus?.();
      }
    }

    void hydrate();

    return () => {
      active = false;
      unlistenSettings?.();
      unlistenStatus?.();
    };
  });
</script>

<svelte:head>
  <title>Heckler Settings</title>
</svelte:head>

<main>
  <h1>Heckler</h1>
  {#if errorMessage}
    <p role="alert">{errorMessage}</p>
  {:else if !settings || !status}
    <p>Loading settings...</p>
  {:else}
    <p>Frequency: {settings.minMinutes}-{settings.maxMinutes} minutes</p>
    <p>Messages in bank: {status.bankSize}</p>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    color: #242424;
    background: #f7f7f7;
    font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  }

  main {
    max-width: 420px;
    margin: 0 auto;
    padding: 2rem;
  }

  @media (prefers-color-scheme: dark) {
    :global(body) {
      color: #f4f4f4;
      background: #242424;
    }
  }
</style>
