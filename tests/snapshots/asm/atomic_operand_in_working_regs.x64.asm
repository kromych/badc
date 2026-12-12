
atomic_operand_in_working_regs.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	movq	%rdx, 0x18(%rsp)
               	movq	%rcx, %rdx
               	movl	$0x64, %r11d
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x5, %r10d
               	movq	%r9, 0x10(%rsp)
               	movq	%r8, 0x8(%rsp)
               	movq	%r11, %rax
               	lock
               	cmpxchgq	%r10, (%rcx)
               	cmpq	$0x64, %rax
               	sete	%r10b
               	movzbq	%r10b, %r10
               	testq	%r10, %r10
               	cmovneq	%r11, %rax
               	movq	0x10(%rsp), %r9
               	movq	0x8(%rsp), %r8
               	leaq	(%rdi,%rsi), %r11
               	movq	%r10, 0x10(%rsp)
               	movq	%r9, 0x8(%rsp)
               	movq	%r11, %r10
               	lock
               	xaddq	%r10, (%rcx)
               	movq	%r10, %rcx
               	movq	0x10(%rsp), %r10
               	movq	0x8(%rsp), %r9
               	testq	%r10, %r10
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	cmpq	$0x9, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	cmpq	$0x9, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%r11, 0x10(%rsp)
               	movq	(%rax), %r10
               	leaq	0x9(%rdi), %rax
               	addq	%rsi, %rax
               	cmpq	%rax, %r10
               	movq	0x10(%rsp), %r11
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	%r11, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rdx, %rax
               	addq	%r8, %rax
               	leaq	(%rax,%r9), %rcx
               	addq	0x30(%rsp), %rcx
               	movq	%rcx, %rax
               	addq	0x38(%rsp), %rax
               	addq	$0x28, %rsp
               	retq

<main>:
               	movl	$0x64, %edx
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x5, %esi
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rcx)
               	cmpq	$0x64, %rax
               	sete	%sil
               	movzbq	%sil, %rsi
               	testq	%rsi, %rsi
               	cmoveq	%rax, %rdx
               	movl	$0x3, %eax
               	movq	%rax, %rdi
               	lock
               	xaddq	%rdi, (%rcx)
               	testq	%rsi, %rsi
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpq	$0x9, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	cmpq	$0x9, %rdi
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0xc, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
