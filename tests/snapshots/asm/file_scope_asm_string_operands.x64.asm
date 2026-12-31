
file_scope_asm_string_operands.x64:	file format elf64-x86-64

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

<main>:
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax), %rcx
               	movabsq	$0x4600454443004241, %r11 # imm = 0x4600454443004241
               	xorq	%r11, %rcx
               	movq	0x8(%rax), %rax
               	movabsq	$0x4a0049484700, %r11   # imm = 0x4A0049484700
               	xorq	%r11, %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	$0x2a, %eax
               	retq
