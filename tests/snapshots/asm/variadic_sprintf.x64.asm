
variadic_sprintf.x64:	file format elf64-x86-64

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
               	pushq	%rbx
               	movl	$0x40, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xb, %edx
               	movl	$0x16, %ecx
               	movl	$0x21, %r8d
               	movl	$0x2c, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0xb, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	movq	(%rbx), %rax
               	movabsq	$0x3333203232203131, %rcx # imm = 0x3333203232203131
               	xorq	%rax, %rcx
               	movl	0x7(%rbx), %eax
               	xorq	$0x34342033, %rax       # imm = 0x34342033
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
