# Assistant

The **Assistant** is a chat with a language model that runs on your own computer, or on another one on your network. It runs tasks on the board's prompt, or on one card. It changes nothing in your library by itself: you look at what it wrote and press the button that uses it.

PromptWaffle does not start a model server. Start one first, such as LM Studio or Ollama, and load a model in it.

## Turning it on

1. Press **Assistant** in the toolbar, and tick **LLM assist** in its panel (or **Use a language model** in **⋯ ▸ Settings…**). Off, PromptWaffle contacts no model server at all.
2. Open the settings (the gear in the panel, or **⋯ ▸ Settings…**). PromptWaffle looks at LM Studio and Ollama on this computer, and at every server you add under **Add a server** with a name and an address (anything with an OpenAI-style API, such as llama.cpp; for example `http://192.168.1.20:1234/v1`). **Look again** asks them all again.
3. Each server that answers lists its models. Press **Use** beside one to talk to it. LM Studio also says what each model can do: **tools**, **sees pictures**, how long a conversation it holds (**up to 128k**), and whether it is **loaded** now.

The light on the **Assistant** button is green when the chosen server answers and red when it does not. A server on this computer is checked every ten seconds; a server on another computer only while the Assistant panel is open, and its light is grey while the panel is closed.

## Settings

- **Let the model think first**: for a reasoning model. Ticked, the model can think before it writes; unticked, it is asked to answer at once, which is much faster.
- **Temperature**: 0 to 2. Empty leaves it to the server.
- **API key**: only if the server asks for one. Type it and press **Save key**. It is kept in your system's credential store (Windows Credential Manager, macOS Keychain) for that server only, never in the data folder, and it is sent only over https or to this computer. **Remove key** forgets it.
- **Free the graphics card**: ticked, LM Studio or Ollama is asked to unload the model as soon as it has finished an answer, and again each time you press **Generate**, so ComfyUI has the graphics card to itself. The next question to the model loads it again. If the model server does not answer within a few seconds, the picture is made anyway. **Unload now** does it at once, and waits up to a minute for a big model to leave.
- **Tasks**: **Open tasks folder** opens `assistant/tasks` in your data folder. Each text file there is a task: the first line is its name, the rest is what the model is told. Edit them or add your own.

## Using it

- **Tasks on the prompt**, such as **Improve the prompt**: choose one in the **Task** list. It reads the open board's prompt; add a note in the box if you like (for example "keep it under 40 words") and press **Send**. **Add as card** puts the answer on the board, **Copy** copies it.
- **One card**: with LLM assist on, each card has an Assistant button that runs a task on that card alone. **Replace card text** changes the card (not its snippet), and Ctrl+Z puts it back.

The conversation is kept while the app is open. **New chat** starts afresh.

**Resend** sends your last message again: its answer (or what went wrong) is taken off and a new one is written in its place. Use it after a failed request or for another try at the same question.

**Stop** ends an answer at once. A long answer is read to the end however long it takes, as long as the model keeps writing; a model that says nothing for ten minutes is given up on.

Your words, and the prompt or card you work on, go only to the server you chose. See also [ComfyUI](ComfyUI).
