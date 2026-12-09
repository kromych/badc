
tail_call_args_from_spill.x64:	file format elf64-x86-64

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

<stir>:
               	movl	<rip>, %eax # <addr>
               	xorl	$0x1, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<sink>:
               	shll	%esi
               	leal	(%rdi,%rsi), %eax
               	leal	(%rdx,%rdx,2), %edx
               	addl	%edx, %eax
               	shll	$0x2, %ecx
               	addl	%ecx, %eax
               	retq

<forward>:
               	subq	$0x78, %rsp
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %rbx
               	leal	0x1(%rbx), %r10d
               	movq	%r10, 0x78(%rsp)
               	leal	0x2(%rbx), %r10d
               	movq	%r10, 0x20(%rsp)
               	leal	0x3(%rbx), %r10d
               	movq	%r10, 0x70(%rsp)
               	leal	0x4(%rbx), %r10d
               	movq	%r10, 0x68(%rsp)
               	leal	0x5(%rbx), %r10d
               	movq	%r10, 0x18(%rsp)
               	leal	0x6(%rbx), %r10d
               	movq	%r10, 0x60(%rsp)
               	leal	0x7(%rbx), %r10d
               	movq	%r10, 0x58(%rsp)
               	leal	0x8(%rbx), %r10d
               	movq	%r10, 0x50(%rsp)
               	leal	0x9(%rbx), %r12d
               	leal	0xa(%rbx), %r10d
               	movq	%r10, 0x48(%rsp)
               	leal	0xb(%rbx), %r10d
               	movq	%r10, 0x40(%rsp)
               	leal	0xc(%rbx), %r10d
               	movq	%r10, 0x38(%rsp)
               	leal	0xd(%rbx), %r10d
               	movq	%r10, 0x10(%rsp)
               	leal	0xe(%rbx), %r10d
               	movq	%r10, 0x30(%rsp)
               	leal	0xf(%rbx), %r10d
               	movq	%r10, 0x28(%rsp)
               	callq	<addr>
               	movl	%ebx, %eax
               	addl	0x78(%rsp), %eax
               	addl	0x70(%rsp), %eax
               	addl	0x68(%rsp), %eax
               	addl	0x60(%rsp), %eax
               	addl	0x58(%rsp), %eax
               	addl	0x50(%rsp), %eax
               	addl	%r12d, %eax
               	addl	0x48(%rsp), %eax
               	addl	0x40(%rsp), %eax
               	addl	0x38(%rsp), %eax
               	addl	0x30(%rsp), %eax
               	addl	0x28(%rsp), %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%r12
               	addq	$0x78, %rsp
               	retq
               	movq	%r12, %rdx
               	movq	0x20(%rsp), %rdi
               	movq	0x18(%rsp), %rsi
               	movq	0x10(%rsp), %rcx
               	popq	%rbx
               	popq	%r12
               	addq	$0x78, %rsp
               	jmp	<addr>

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movl	$0xa, 0x18(%rsp)
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	cmpl	$0xbf, %ebx
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
