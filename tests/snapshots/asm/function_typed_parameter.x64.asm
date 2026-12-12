
function_typed_parameter.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<apply>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<apply_bare>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<passthrough>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<doubler>:
               	shll	%edi
               	movq	%rdi, %rax
               	retq

<take_slot>:
               	movslq	%edi, %rdi
               	leaq	<rip>, %rax # <addr>
               	shlq	$0x2, %rdi
               	addq	%rdi, %rax
               	retq

<plain_func>:
               	leal	0x1(%rdi), %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
