
anon_union_nested_init.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x3, 0x30(%rsp)
               	movl	$0x5, 0x38(%rsp)
               	movl	0x30(%rsp), %ebx
               	movl	0x38(%rsp), %ebp
               	leaq	0x20(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movb	%bl, 0x20(%rsp)
               	movb	%bpl, 0x21(%rsp)
               	leal	(%rbx,%rbp), %eax
               	movb	%al, 0x22(%rsp)
               	movl	%ebx, %eax
               	imull	%ebp, %eax
               	movb	%al, 0x23(%rsp)
               	callq	<addr>
               	movzbq	(%rax), %rcx
               	movl	%ebx, %edx
               	andl	$0xff, %edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	0x3(%rax), %rax
               	imull	%ebx, %ebp
               	andl	$0xff, %ebp
               	cmpl	%ebp, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x38, %rsp
               	retq
               	movl	$0x6070809, 0x18(%rsp)  # imm = 0x6070809
               	movl	%ebx, 0x1c(%rsp)
               	leaq	0x18(%rsp), %rdi
               	callq	<addr>
               	cmpb	$0x9, (%rax)
               	jne	<addr>
               	cmpb	$0x6, 0x3(%rax)
               	jne	<addr>
               	cmpl	%ebx, 0x4(%rax)
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
