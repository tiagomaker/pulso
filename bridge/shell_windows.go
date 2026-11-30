package main

import (
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
)

func gitBash() string {
	if file := os.Getenv("CLAUDE_CODE_GIT_BASH_PATH"); filepath.IsAbs(file) {
		if info, err := os.Stat(file); err == nil && !info.IsDir() {
			return file
		}
	}
	roots := []string{}
	if git, err := exec.LookPath("git.exe"); err == nil {
		roots = append(roots, filepath.Dir(git), filepath.Dir(filepath.Dir(git)))
	}
	for _, env := range []string{"ProgramFiles", "ProgramFiles(x86)", "LocalAppData"} {
		if root := os.Getenv(env); root != "" {
			roots = append(roots, filepath.Join(root, "Git"), filepath.Join(root, "Programs", "Git"))
		}
	}
	for _, root := range roots {
		file := filepath.Join(root, "bin", "bash.exe")
		if info, err := os.Stat(file); err == nil && !info.IsDir() {
			return file
		}
	}
	return ""
}

func shellCommand(command string) *exec.Cmd {
	var cmd *exec.Cmd
	if bash := gitBash(); bash != "" {
		cmd = exec.Command(bash, "-c", command)
	} else {
		shell := "powershell.exe"
		if pwsh, err := exec.LookPath("pwsh.exe"); err == nil {
			shell = pwsh
		}
		cmd = exec.Command(shell, "-NoProfile", "-NonInteractive", "-Command", command)
	}
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true}
	return cmd
}
