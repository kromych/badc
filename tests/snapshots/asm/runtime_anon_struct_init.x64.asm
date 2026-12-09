
runtime_anon_struct_init.x64:	file format elf64-x86-64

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

<opaque>:
               	subq	$0x18, %rsp
               	movq	%rdi, 0x8(%rsp)
               	movq	0x8(%rsp), %rax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x70, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	$0x0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	movq	%rax, 0x70(%rsp)
               	movq	$0x10, 0x78(%rsp)
               	movq	0x70(%rsp), %rbx
               	movq	0x78(%rsp), %r12
               	leaq	0x28(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movups	%xmm14, 0x10(%rdi)
               	movl	$0x1, 0x28(%rsp)
               	movq	%rbx, 0x30(%rsp)
               	movq	%r12, 0x38(%rsp)
               	movl	$0x7, 0x40(%rsp)
               	leaq	0x50(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movl	$0x2, 0x50(%rsp)
               	movq	%rbx, 0x58(%rsp)
               	movq	%r12, 0x60(%rsp)
               	movl	$0x8, 0x68(%rsp)
               	callq	<addr>
               	movq	%rax, %r13
               	leaq	0x50(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x1, (%r13)
               	jne	<addr>
               	cmpq	%rbx, 0x8(%r13)
               	jne	<addr>
               	cmpq	%r12, 0x10(%r13)
               	jne	<addr>
               	cmpl	$0x7, 0x18(%r13)
               	je	<addr>
               	movl	$0x1, %eax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x70, %rsp
               	retq
               	leaq	0x60(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0x3, 0x60(%rsp)
               	movq	%rbx, 0x68(%rsp)
               	callq	<addr>
               	cmpl	$0x3, (%rax)
               	jne	<addr>
               	cmpq	%rbx, 0x8(%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x70, %rsp
               	retq
               	movq	$0x18, 0x78(%rsp)
               	movq	0x78(%rsp), %r12
               	leaq	0x48(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movups	%xmm14, 0x10(%rdi)
               	movq	$0x0, 0x20(%rdi)
               	movl	$0x9, 0x48(%rsp)
               	movl	$0x4, 0x50(%rsp)
               	movq	%rbx, 0x58(%rsp)
               	movq	%r12, 0x60(%rsp)
               	movl	$0x5, 0x68(%rsp)
               	callq	<addr>
               	cmpl	$0x9, (%rax)
               	jne	<addr>
               	cmpl	$0x4, 0x8(%rax)
               	jne	<addr>
               	cmpq	%rbx, 0x10(%rax)
               	jne	<addr>
               	cmpq	%r12, 0x18(%rax)
               	jne	<addr>
               	cmpl	$0x5, 0x20(%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x70, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x70, %rsp
               	retq
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	cmpl	$0x2, (%rax)
               	jne	<addr>
               	cmpq	%rbx, 0x8(%rax)
               	jne	<addr>
               	cmpq	%r12, 0x10(%rax)
               	jne	<addr>
               	cmpl	$0x8, 0x18(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
