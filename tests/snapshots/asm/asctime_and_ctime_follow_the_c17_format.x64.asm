
asctime_and_ctime_follow_the_c17_format.x64:	file format elf64-x86-64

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
               	subq	$0x90, %rsp
               	pushq	%rbx
               	movl	$0x1, %ebx
               	leaq	0x58(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movq	$0x0, 0x30(%rax)
               	movabsq	$0x2a0000000d, %rax     # imm = 0x2A0000000D
               	movq	%rax, 0x58(%rsp)
               	movl	$0x3, 0x60(%rsp)
               	movl	%ebx, 0x64(%rsp)
               	movl	$0xb, 0x6c(%rsp)
               	imulq	$0x24924925, %rbx, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	imulq	$0x7, %rax, %rcx
               	movq	%rbx, %rax
               	subq	%rcx, %rax
               	movl	%eax, 0x70(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	shlq	$0x2, %rax
               	addq	%rax, %rcx
               	movq	%rbx, %r8
               	leaq	0x18(%rsp), %rdi
               	movl	$0x20, %esi
               	leaq	<rip>, %rdx # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rdi
               	leaq	0x18(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x58(%rsp), %rdi
               	leaq	0x38(%rsp), %rsi
               	nop
               	callq	<addr>
               	leaq	0x38(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	0x18(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x1f, %ebx
               	jle	<addr>
               	movq	$0x4e644515, 0x50(%rsp) # imm = 0x4E644515
               	leaq	0x50(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rdi
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	0x70(%rsp), %rdi
               	callq	<addr>
               	leaq	0x50(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rdi
               	leaq	0x70(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x21, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movl	$0x20, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movq	%rbx, %rax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
