
memory_ops.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, %rbp
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movabsq	$0x4141414141414141, %rax # imm = 0x4141414141414141
               	movq	%rax, (%rbp)
               	movw	$0x41, 0x8(%rbp)
               	movq	%rax, (%rbx)
               	movw	$0x41, 0x8(%rbx)
               	movq	%rbp, %rdi
               	movq	%rbx, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movb	$0x42, 0x5(%rbx)
               	movq	%rbp, %rdi
               	movq	%rbx, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
