
nans_across_joins.x64:	file format elf64-x86-64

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

<last_word>:
               	movsd	(%rdi), %xmm1
               	movl	$0x1, %ecx
               	jmp	<addr>
               	incq	%rcx
               	movq	%xmm1, %rax
               	cmpl	%esi, %ecx
               	jge	<addr>
               	movl	(%rdx), %eax
               	ucomisd	%xmm0, %xmm1
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	addl	%r8d, %eax
               	movl	%eax, (%rdx)
               	testb	$0x1, %cl
               	je	<addr>
               	vmovq	(%rdi,%rcx,8), %xmm1
               	nop
               	jmp	<addr>
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	%xmm1, %xmm0, %xmm1
               	jmp	<addr>
               	retq

<exchange>:
               	movsd	(%rdi), %xmm2
               	movsd	0x8(%rdi), %xmm4
               	movsd	(%rsi), %xmm1
               	movsd	0x8(%rsi), %xmm3
               	xorps	%xmm0, %xmm0
               	ucomisd	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	jne	<addr>
               	addsd	%xmm3, %xmm0
               	ucomisd	<rip>, %xmm2 # <addr>
               	jp	<addr>
               	jne	<addr>
               	addsd	%xmm4, %xmm0
               	ucomisd	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	jne	<addr>
               	addsd	%xmm3, %xmm0
               	ucomisd	<rip>, %xmm2 # <addr>
               	jp	<addr>
               	jne	<addr>
               	addsd	%xmm4, %xmm0
               	ucomisd	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	jne	<addr>
               	addsd	%xmm3, %xmm0
               	movsd	%xmm1, (%rdi)
               	movsd	%xmm3, 0x8(%rdi)
               	movsd	%xmm2, (%rsi)
               	movsd	%xmm4, 0x8(%rsi)
               	retq
               	xorps	%xmm0, %xmm0
               	jmp	<addr>

<main>:
               	subq	$0x68, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movabsq	$0x3ff0000000000000, %rbp # imm = 0x3FF0000000000000
               	movq	%rbx, %r14
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	leaq	<rip>, %rax # <addr>
               	leal	0x3(%rbx), %ecx
               	andq	$0x7, %rcx
               	movq	(%rax,%rcx,8), %r15
               	movq	%rbp, 0x38(%rsp)
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, 0x40(%rsp)
               	movq	%r15, 0x48(%rsp)
               	movl	$0x0, 0x30(%rsp)
               	movq	%rbp, %xmm0
               	leaq	0x38(%rsp), %rdi
               	movl	$0x2, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	movq	%rax, %r13
               	leaq	0x38(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	movq	%rbp, %xmm0
               	movl	$0x1, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rbp, %xmm0
               	leaq	0x38(%rsp), %rdi
               	movl	$0x3, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rbx,8), %rcx
               	cmpq	%rcx, %r13
               	jne	<addr>
               	nopl	(%rax)
               	cmpq	%rcx, %r12
               	jne	<addr>
               	movq	%rax, %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	cmpl	$0x2, 0x30(%rsp)
               	je	<addr>
               	movl	$0x1, %r14d
               	movq	%rax, %xmm0
               	movl	0x30(%rsp), %r8d
               	movq	%rbx, %rsi
               	movq	%r12, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	leaq	0x50(%rsp), %rax
               	movq	%rbp, 0x50(%rsp)
               	movabsq	$0x4008000000000000, %r13 # imm = 0x4008000000000000
               	movq	%r13, 0x58(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rbx,8), %rcx
               	movq	%rcx, 0x60(%rsp)
               	movq	%r15, 0x68(%rsp)
               	leaq	0x70(%rsp), %rdi
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	leaq	0x10(%rdi), %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	0x70(%rsp), %rdx
               	movq	0x78(%rsp), %rcx
               	movq	0x80(%rsp), %r8
               	movq	0x88(%rsp), %r9
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpq	(%rax,%rbx,8), %rdx
               	jne	<addr>
               	cmpq	%r15, %rcx
               	jne	<addr>
               	cmpq	%rbp, %r8
               	jne	<addr>
               	cmpq	%r13, %r9
               	je	<addr>
               	movl	$0x1, %r14d
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	jmp	<addr>
               	movq	%r14, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x68, %rsp
               	retq
