
late_constant_arguments_reach_the_callee.x64:	file format elf64-x86-64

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

<f>:
               	imulq	$0x4324, %rsi, %rax     # imm = 0x4324
               	retq

<main>:
               	pushq	%rax
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rsi # <addr>
               	movl	$0x4324, %edi           # imm = 0x4324
               	callq	<addr>
               	cmpq	$0xc96c, %rax           # imm = 0xC96C
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
