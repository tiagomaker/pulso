package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"time"
)

type window struct {
	Used   *float64 `json:"used_percentage,omitempty"`
	Resets int64    `json:"resets_at,omitempty"`
}

type statusLine struct {
	Command string `json:"command"`
}

type statusConfiguration struct {
	Previous *statusLine `json:"previousStatusLine"`
}

func writeJSON(file string, value any) error {
	dir := filepath.Dir(file)
	if err := os.MkdirAll(dir, 0700); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(dir, ".pulso-*")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	encodeError := json.NewEncoder(tmp).Encode(value)
	closeError := tmp.Close()
	if encodeError != nil {
		return encodeError
	}
	if closeError != nil {
		return closeError
	}
	return os.Rename(tmp.Name(), file)
}

func captureClaude(dir string, input []byte) {
	var data struct {
		RateLimits map[string]window `json:"rate_limits"`
	}
	if json.Unmarshal(input, &data) == nil {
		allowed := make(map[string]window)
		for _, label := range []string{"five_hour", "seven_day", "spend_limit"} {
			value := data.RateLimits[label]
			if value.Used != nil && *value.Used >= 0 && *value.Used <= 100 {
				allowed[label] = value
			}
		}
		if len(allowed) > 0 {
			_ = writeJSON(filepath.Join(dir, "limits.json"), map[string]any{"at": time.Now().UnixMilli(), "rateLimits": allowed})
		}
	}

	config, err := os.ReadFile(filepath.Join(dir, "statusline.json"))
	var settings statusConfiguration
	if err != nil || json.Unmarshal(config, &settings) != nil || settings.Previous == nil || settings.Previous.Command == "" {
		return
	}
	command := shellCommand(settings.Previous.Command)
	command.Stdin = bytes.NewReader(input)
	command.Stdout = os.Stdout
	command.Stderr = os.Stderr
	_ = command.Run()
}

func captureCodex(dir string, input []byte) {
	var data struct {
		Event     string          `json:"hook_event_name"`
		SessionID string          `json:"session_id"`
		TurnID    string          `json:"turn_id"`
		Cwd       string          `json:"cwd"`
		ToolInput json.RawMessage `json:"tool_input"`
	}
	if json.Unmarshal(input, &data) != nil || data.Event != "PermissionRequest" || data.SessionID == "" {
		return
	}
	var tool struct {
		Description string `json:"description"`
	}
	_ = json.Unmarshal(data.ToolInput, &tool)
	message := []rune(tool.Description)
	if len(message) > 700 {
		message = append(message[:699], '…')
	}
	file := fmt.Sprintf("%x.json", sha256.Sum256([]byte(data.SessionID)))
	_ = writeJSON(filepath.Join(dir, "approvals", file), map[string]any{
		"sessionId": data.SessionID,
		"turnId":    data.TurnID,
		"cwd":       filepath.Base(data.Cwd),
		"message":   string(message),
		"at":        time.Now().UnixMilli(),
	})
}

func main() {
	if len(os.Args) != 2 {
		return
	}
	program, err := os.Executable()
	if err != nil {
		return
	}
	input, err := io.ReadAll(io.LimitReader(os.Stdin, 8*1024*1024))
	if err != nil {
		return
	}
	dir := filepath.Dir(program)
	switch os.Args[1] {
	case "claude-status":
		captureClaude(dir, input)
	case "codex-approval":
		captureCodex(dir, input)
	}
}
