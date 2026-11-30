<script lang="ts">
  import { onMount } from "svelte";
  import {
    addCustomMessage,
    getSettings,
    getStatus,
    isTauri,
    listCustomMessages,
    onSettingsChanged,
    onStatusChanged,
    removeCustomMessage,
    sendTestNotification,
    setAutostart,
    updateSettings,
  } from "$lib/api";
  import type { Category, Message, Settings, Status } from "$lib/types";
  import type { UnlistenFn } from "@tauri-apps/api/event";

  const categories: { id: Category; label: string }[] = [
    { id: "dev", label: "Development" },
    { id: "finance", label: "Finance" },
    { id: "motivation", label: "Motivation" },
    { id: "wellness", label: "Wellness" },
  ];

  let settings = $state<Settings | null>(null);
  let status = $state<Status | null>(null);
  let customMessages = $state<Message[]>([]);
  let errorMessage = $state<string | null>(null);
  let customMessagesError = $state<string | null>(null);
  let saveErrorMessage = $state<string | null>(null);
  let testMessage = $state<string | null>(null);
  let minMinutesInput = $state("");
  let maxMinutesInput = $state("");
  let hasPendingChanges = $state(false);
  let savingCount = $state(0);
  let sendingTest = $state(false);
  let autostartPending = $state(false);
  let newMessageText = $state("");
  let newMessageCategory = $state<Category>("dev");
  let newMessageIntensity = $state(2);
  let addingMessage = $state(false);
  let removingMessageId = $state<string | null>(null);
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let saveRevision = 0;

  onMount(() => {
    if (!isTauri()) {
      errorMessage = "Open Heckler settings from the tray app.";
      return;
    }

    let active = true;
    let unlistenSettings: UnlistenFn | undefined;
    let unlistenStatus: UnlistenFn | undefined;

    function applySettings(value: Settings) {
      settings = value;
      minMinutesInput = String(value.minMinutes);
      maxMinutesInput = String(value.maxMinutes);
    }

    async function hydrate() {
      try {
        unlistenSettings = await onSettingsChanged((value) => {
          if (active && !hasPendingChanges) {
            applySettings(value);
          }
        });
        unlistenStatus = await onStatusChanged((value) => {
          if (active) {
            status = value;
          }
        });

        const [loadedSettings, loadedStatus] = await Promise.all([
          getSettings(),
          getStatus(),
        ]);
        if (active) {
          applySettings(loadedSettings);
          status = loadedStatus;
        }
        try {
          const loadedMessages = await listCustomMessages();
          if (active) {
            customMessages = loadedMessages;
          }
        } catch (error: unknown) {
          if (active) {
            customMessagesError =
              error instanceof Error ? error.message : String(error);
          }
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
      if (saveTimer !== undefined) {
        clearTimeout(saveTimer);
      }
      unlistenSettings?.();
      unlistenStatus?.();
    };
  });

  function scheduleSave() {
    hasPendingChanges = true;
    saveErrorMessage = null;
    saveRevision += 1;
    if (saveTimer !== undefined) {
      clearTimeout(saveTimer);
    }
    saveTimer = setTimeout(() => {
      saveTimer = undefined;
      if (settings) {
        void persistSettings(saveRevision, {
          ...settings,
          categories: [...settings.categories],
          quietHours: { ...settings.quietHours },
        });
      }
    }, 300);
  }

  async function persistSettings(revision: number, draft: Settings) {
    savingCount += 1;
    try {
      const saved = await updateSettings(draft);
      if (revision === saveRevision) {
        settings = saved;
        minMinutesInput = String(saved.minMinutes);
        maxMinutesInput = String(saved.maxMinutes);
        hasPendingChanges = false;
      }
    } catch (error: unknown) {
      if (revision === saveRevision) {
        saveErrorMessage =
          error instanceof Error ? error.message : String(error);
      }
    } finally {
      savingCount -= 1;
    }
  }

  function updateMinMinutes(event: Event) {
    if (!settings) {
      return;
    }
    const input = event.currentTarget as HTMLInputElement;
    minMinutesInput = input.value;
    const value = input.valueAsNumber;
    if (!Number.isInteger(value) || value < 1) {
      return;
    }
    settings.minMinutes = value;
    if (settings.maxMinutes < value) {
      settings.maxMinutes = value;
      maxMinutesInput = String(value);
    }
    scheduleSave();
  }

  function updateMaxMinutes(event: Event) {
    if (!settings) {
      return;
    }
    const input = event.currentTarget as HTMLInputElement;
    maxMinutesInput = input.value;
    const value = input.valueAsNumber;
    if (!Number.isInteger(value) || value < settings.minMinutes) {
      return;
    }
    settings.maxMinutes = value;
    scheduleSave();
  }

  function resetMinMinutesInput() {
    const value = Number(minMinutesInput);
    if (settings && (!Number.isInteger(value) || value < 1)) {
      minMinutesInput = String(settings.minMinutes);
    }
  }

  function resetMaxMinutesInput() {
    const value = Number(maxMinutesInput);
    if (settings && (!Number.isInteger(value) || value < settings.minMinutes)) {
      maxMinutesInput = String(settings.maxMinutes);
    }
  }

  function updateCategory(category: Category, event: Event) {
    if (!settings) {
      return;
    }
    const input = event.currentTarget as HTMLInputElement;
    const selected = settings.categories.filter((item) => item !== category);
    if (input.checked) {
      selected.push(category);
    }
    if (selected.length === 0) {
      input.checked = true;
      return;
    }
    settings.categories = selected;
    scheduleSave();
  }

  function updateIntensity(event: Event) {
    if (!settings) {
      return;
    }
    const value = Number((event.currentTarget as HTMLSelectElement).value);
    if (Number.isInteger(value) && value >= 1 && value <= 3) {
      settings.maxIntensity = value;
      scheduleSave();
    }
  }

  function updateQuietHoursEnabled(event: Event) {
    if (!settings) {
      return;
    }
    settings.quietHours.enabled = (
      event.currentTarget as HTMLInputElement
    ).checked;
    scheduleSave();
  }

  function updateQuietHourTime(field: "start" | "end", event: Event) {
    if (!settings) {
      return;
    }
    const value = (event.currentTarget as HTMLInputElement).value;
    if (/^(?:[01]\d|2[0-3]):[0-5]\d$/.test(value)) {
      settings.quietHours[field] = value;
      scheduleSave();
    }
  }

  function resetQuietHourTime(field: "start" | "end", event: Event) {
    if (!settings) {
      return;
    }
    const input = event.currentTarget as HTMLInputElement;
    if (!/^(?:[01]\d|2[0-3]):[0-5]\d$/.test(input.value)) {
      input.value = settings.quietHours[field];
    }
  }

  async function updateAutostart(event: Event) {
    if (!settings) {
      return;
    }
    const input = event.currentTarget as HTMLInputElement;
    autostartPending = true;
    saveErrorMessage = null;
    try {
      settings.autostart = await setAutostart(input.checked);
    } catch (error: unknown) {
      input.checked = settings.autostart;
      saveErrorMessage = error instanceof Error ? error.message : String(error);
    } finally {
      autostartPending = false;
    }
  }

  function updateNewMessageCategory(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value;
    const category = categories.find((option) => option.id === value);
    if (category) {
      newMessageCategory = category.id;
    }
  }

  function updateNewMessageIntensity(event: Event) {
    const value = Number((event.currentTarget as HTMLSelectElement).value);
    if (Number.isInteger(value) && value >= 1 && value <= 3) {
      newMessageIntensity = value;
    }
  }

  async function addMessage() {
    if (!newMessageText.trim()) {
      customMessagesError = "Message text cannot be empty.";
      return;
    }
    addingMessage = true;
    customMessagesError = null;
    try {
      const message = await addCustomMessage(
        newMessageText,
        newMessageCategory,
        newMessageIntensity,
      );
      customMessages = [...customMessages, message];
      newMessageText = "";
    } catch (error: unknown) {
      customMessagesError =
        error instanceof Error ? error.message : String(error);
    } finally {
      addingMessage = false;
    }
  }

  async function removeMessage(id: string) {
    removingMessageId = id;
    customMessagesError = null;
    try {
      await removeCustomMessage(id);
      customMessages = customMessages.filter((message) => message.id !== id);
    } catch (error: unknown) {
      customMessagesError =
        error instanceof Error ? error.message : String(error);
    } finally {
      removingMessageId = null;
    }
  }

  async function sendTest() {
    sendingTest = true;
    testMessage = null;
    try {
      await sendTestNotification();
      testMessage = "Test notification sent.";
    } catch (error: unknown) {
      testMessage = error instanceof Error ? error.message : String(error);
    } finally {
      sendingTest = false;
    }
  }
</script>

<svelte:head>
  <title>Heckler Settings</title>
</svelte:head>

<main>
  <header>
    <h1>Heckler</h1>
    {#if status}
      <p class="status">
        {#if status.nextFireAt}
          Next roast: {new Date(status.nextFireAt).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
          })}
        {:else}
          Scheduling next roast...
        {/if}
      </p>
    {/if}
  </header>
  {#if errorMessage}
    <p role="alert">{errorMessage}</p>
  {:else if !settings || !status}
    <p>Loading settings...</p>
  {:else}
    <section>
      <h2>Frequency</h2>
      <div class="frequency">
        <label>
          Minimum
          <input
            type="number"
            min="1"
            step="1"
            value={minMinutesInput}
            disabled={autostartPending}
            oninput={updateMinMinutes}
            onblur={resetMinMinutesInput}
          />
        </label>
        <label>
          Maximum
          <input
            type="number"
            min={settings.minMinutes}
            step="1"
            value={maxMinutesInput}
            disabled={autostartPending}
            oninput={updateMaxMinutes}
            onblur={resetMaxMinutesInput}
          />
        </label>
      </div>
    </section>

    <section>
      <h2>Content</h2>
      <fieldset>
        <legend>Categories</legend>
        {#each categories as category (category.id)}
          <label class="choice">
            <input
              type="checkbox"
              checked={settings.categories.includes(category.id)}
              disabled={autostartPending}
              onchange={(event) => updateCategory(category.id, event)}
            />
            {category.label}
          </label>
        {/each}
      </fieldset>
      <label class="intensity">
        Maximum intensity
        <select
          value={settings.maxIntensity}
          disabled={autostartPending}
          onchange={updateIntensity}
          aria-label="Maximum intensity"
        >
          <option value="1">Gentle</option>
          <option value="2">Spicy</option>
          <option value="3">Brutal</option>
        </select>
      </label>
    </section>

    <section>
      <h2>Custom roasts</h2>
      {#if customMessagesError}
        <p role="alert">{customMessagesError}</p>
      {/if}
      {#if customMessages.length === 0}
        <p class="muted">No custom messages yet.</p>
      {:else}
        <ul class="custom-list">
          {#each customMessages as message (message.id)}
            <li>
              <div>
                <p>{message.text}</p>
                <span class="muted">
                  {message.category} · intensity {message.intensity}
                </span>
              </div>
              <button
                class="remove-button"
                type="button"
                disabled={removingMessageId !== null}
                onclick={() => removeMessage(message.id)}
                aria-label={`Remove custom message: ${message.text}`}
              >
                {removingMessageId === message.id ? "Removing..." : "Remove"}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <label class="message-text">
        Message
        <textarea
          bind:value={newMessageText}
          maxlength="140"
          rows="3"
          placeholder="Write a short roast..."></textarea>
      </label>
      <div class="frequency custom-options">
        <label>
          Category
          <select
            value={newMessageCategory}
            onchange={updateNewMessageCategory}
          >
            {#each categories as category (category.id)}
              <option value={category.id}>{category.label}</option>
            {/each}
          </select>
        </label>
        <label>
          Intensity
          <select
            value={newMessageIntensity}
            onchange={updateNewMessageIntensity}
          >
            <option value="1">Gentle</option>
            <option value="2">Spicy</option>
            <option value="3">Brutal</option>
          </select>
        </label>
      </div>
      <button
        type="button"
        onclick={addMessage}
        disabled={addingMessage || !newMessageText.trim()}
      >
        {addingMessage ? "Adding..." : "Add custom message"}
      </button>
    </section>

    <section>
      <h2>Quiet hours</h2>
      <label class="choice quiet-toggle">
        <input
          type="checkbox"
          checked={settings.quietHours.enabled}
          disabled={autostartPending}
          onchange={updateQuietHoursEnabled}
        />
        Enable quiet hours
      </label>
      <div class="frequency">
        <label>
          Start
          <input
            type="time"
            value={settings.quietHours.start}
            disabled={!settings.quietHours.enabled || autostartPending}
            onchange={(event) => updateQuietHourTime("start", event)}
            onblur={(event) => resetQuietHourTime("start", event)}
          />
        </label>
        <label>
          End
          <input
            type="time"
            value={settings.quietHours.end}
            disabled={!settings.quietHours.enabled || autostartPending}
            onchange={(event) => updateQuietHourTime("end", event)}
            onblur={(event) => resetQuietHourTime("end", event)}
          />
        </label>
      </div>
    </section>

    <section>
      <h2>System</h2>
      <label class="choice">
        <input
          type="checkbox"
          checked={settings.autostart}
          disabled={autostartPending || hasPendingChanges || savingCount > 0}
          onchange={updateAutostart}
        />
        Launch Heckler at login
      </label>
    </section>

    <section class="actions">
      <button type="button" onclick={sendTest} disabled={sendingTest}>
        {sendingTest ? "Sending..." : "Send test notification"}
      </button>
      <p
        class="feedback"
        class:error={Boolean(saveErrorMessage)}
        aria-live="polite"
      >
        {#if savingCount > 0}
          Saving...
        {:else if saveErrorMessage}
          {saveErrorMessage}
        {:else if testMessage}
          {testMessage}
        {:else}
          Settings save automatically.
        {/if}
      </p>
      <p class="bank-size">{status.bankSize} messages available</p>
    </section>
  {/if}
</main>

<style>
  :global(:root) {
    font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
    color: #252525;
    background: #f7f7f7;
    font-synthesis: none;
    text-rendering: optimizeLegibility;
    --surface: #fff;
    --border: #d7d7d7;
    --muted: #656565;
    --accent: #7146c6;
  }

  :global(body) {
    margin: 0;
  }

  :global(*) {
    box-sizing: border-box;
  }

  main {
    max-width: 480px;
    margin: 0 auto;
    padding: 1.5rem;
  }

  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 1.25rem;
  }

  h1,
  h2,
  p {
    margin-top: 0;
  }

  h1 {
    margin-bottom: 0;
    font-size: 1.6rem;
  }

  h2 {
    margin-bottom: 1rem;
    font-size: 1rem;
  }

  section {
    margin: 1rem 0;
    padding: 1rem;
    border: 1px solid var(--border);
    border-radius: 0.75rem;
    background: var(--surface);
  }

  .status,
  .feedback,
  .bank-size {
    color: var(--muted);
    font-size: 0.85rem;
  }

  .status {
    margin: 0;
  }

  .frequency {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
  }

  .frequency label,
  .intensity {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    font-size: 0.9rem;
  }

  input[type="number"],
  select,
  textarea {
    width: 100%;
    min-height: 2.5rem;
    padding: 0.5rem;
    color: inherit;
    border: 1px solid var(--border);
    border-radius: 0.4rem;
    background: var(--surface);
    font: inherit;
  }

  .message-text {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin-bottom: 1rem;
    font-size: 0.9rem;
  }

  textarea {
    resize: vertical;
  }

  .custom-options {
    margin-bottom: 1rem;
  }

  .custom-list {
    display: grid;
    gap: 0.75rem;
    margin: 0 0 1rem;
    padding: 0;
    list-style: none;
  }

  .custom-list li {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    padding-bottom: 0.75rem;
    border-bottom: 1px solid var(--border);
  }

  .custom-list p {
    margin-bottom: 0.25rem;
  }

  .muted,
  .custom-list span {
    color: var(--muted);
    font-size: 0.85rem;
  }

  .remove-button {
    flex: 0 0 auto;
    min-height: 2rem;
    padding: 0.25rem 0.5rem;
    color: inherit;
    border: 1px solid var(--border);
    background: transparent;
  }

  fieldset {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.75rem;
    margin: 0 0 1rem;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: 0.75rem;
    font-size: 0.9rem;
  }

  .choice {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  input[type="checkbox"] {
    accent-color: var(--accent);
  }

  button {
    min-height: 2.6rem;
    padding: 0.5rem 0.9rem;
    color: #fff;
    border: 0;
    border-radius: 0.45rem;
    background: var(--accent);
    font: inherit;
    cursor: pointer;
  }

  button:disabled {
    cursor: wait;
    opacity: 0.65;
  }

  .actions p {
    margin: 0.75rem 0 0;
  }

  [role="alert"],
  .feedback.error {
    color: #b42318;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      color: #f4f4f4;
      background: #202020;
      --surface: #2b2b2b;
      --border: #4a4a4a;
      --muted: #b6b6b6;
      --accent: #a38be8;
    }

    button {
      color: #17121e;
    }
  }
</style>
