import { computed, onUnmounted, ref } from 'vue';

export function useCopy(elementId: string) {
    const copied = ref<boolean | null>(null);
    let timer: ReturnType<typeof setTimeout> | undefined;

    async function copy() {
        const element = document.getElementById(elementId);

        if (!element) {
            return;
        }

        try {
            await navigator.clipboard.writeText(element.textContent ?? '');
            copied.value = true;
        } catch {
            window.getSelection()?.selectAllChildren(element);
            copied.value = false;
        }

        clearTimeout(timer);
        timer = setTimeout(() => (copied.value = null), 4000);
    }

    const label = computed(() => {
        if (copied.value === null) {
            return 'Copy';
        }

        return copied.value ? 'Copied' : 'Selected';
    });

    const announcement = computed(() => {
        if (copied.value === null) {
            return '';
        }

        return copied.value
            ? 'Copied to clipboard'
            : 'The browser blocked copying. The text is selected: press Ctrl+C or Cmd+C.';
    });

    onUnmounted(() => clearTimeout(timer));

    return { copied, copy, label, announcement };
}
