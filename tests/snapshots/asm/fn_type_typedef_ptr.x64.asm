
fn_type_typedef_ptr.x64:	file format elf64-x86-64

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

<cr_init>:
               	movl	$0x7, (%rdi)
               	movq	%rdx, 0x8(%rdi)
               	retq

<inc>:
               	leal	0x1(%rdi), %eax
               	retq

<apply>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<apply2>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<deref_call>:
               	pushq	%rax
               	movq	(%rdi), %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<grouped>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<via_alias>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<main>:
               	pushq	%rax
               	movq	$0x2a, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movl	$0x6, %edi
               	callq	*%rax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
