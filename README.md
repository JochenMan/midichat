# midichat

`midichat` is a command-line application that allows a large language model (LLM) to interact with MIDI devices. It acts as a bridge, enabling the LLM to play musical notes and read user input from a MIDI keyboard. This interactive setup allows you to keep your hands on your keyboard, collaboratively developing chord progressions with the AI, much like working with a music teacher (I guess).

## Features

- Play musical events (notes and rests) on a MIDI device.
- Read MIDI events from a connected keyboard.
- Collapse played notes into chords.
- Exposes a tool server for LLMs to interact with MIDI devices.

## Usage

1.  **Configure your MIDI ports:**

    Create a `config.toml` file in the same directory as the `midichat` executable with the following content:

    ```toml
    [midi]
    output_port = "Your MIDI Output Port Name"
    input_port = "Your MIDI Input Port Name"
    ```

    Replace `"Your MIDI Output Port Name"` and `"Your MIDI Input Port Name"` with the actual names of your MIDI devices.
    The server will only start if the specified MIDI input and output ports are correctly configured.

2.  **Run the application:**

    ```bash
    cargo run --release
    ```

3.  **Integrate with Gemini CLI:**

    Add the full path to the `midichat` binary to your `~/.gemini/settings.json` file under the `servers` configuration. For example:

    ```json
    {
      "mcpServers": {
        "midichat": {
          "command": "<full_path_to_midichat_binary>"
        },
      }
    }
    ```
    (Replace `<full_path_to_midichat_binary>` with the actual path, e.g., `/home/jochen/git/midichat/target/release/midichat`)

### Practicing Chord Progressions with `fetch_collapsed_events`

The `fetch_collapsed_events` function can be used to practice chord progressions. By playing chords on your MIDI keyboard, the LLM can "listen" to your input and provide feedback or generate follow-up exercises.

**Important Hint:** Currently, the system collapses all notes played between two rests into a single chord. To ensure `midichat` accurately registers distinct chord progressions, avoid continuous key presses between chords; briefly release all keys between each chord you play. This mechanism is still under construction and will be improved in future updates.

## How it works

`midichat` starts a tool server that an LLM can connect to. The server exposes the following tools:

-   `play_events`: Plays a sequence of musical events on the MIDI output device.
-   `fetch_collapsed_events`: Fetches MIDI events from the MIDI input device, collapses them into chords, and returns them to the LLM.

This allows for a natural interaction where a user can ask an LLM to play music, and the LLM can use `midichat` to fulfill the request. The LLM can also be aware of the user's input from a MIDI keyboard.

## Gemini CLI Integration Example

Once `midichat` is built and configured in `~/.gemini/settings.json`, you can prompt the Gemini CLI like this:

```
Play a Cm7 chord using the midichat MCP Server.
```

And your MIDI keyboard will be played by Gemini CLI!
