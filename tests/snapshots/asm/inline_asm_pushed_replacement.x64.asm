
inline_asm_pushed_replacement.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rdi # <addr>
		...
               	addb	%ch, %cl

<cs_inner>:
               	leal	0x5(%rdi), %eax
               	retq

<main>:
               	pushq	%rax
               	movl	$0x25, %edi
               	callq	<addr>
               	cmpl	$0x2a, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x2a, %eax
               	popq	%r11
               	retq

<cs_wrapper>:
               	pushq	%rcx
               	pushq	%rdx
               	pushq	%rsi
               	callq	<addr>
               	popq	%rsi
               	popq	%rdx
               	popq	%rcx
               	retq
