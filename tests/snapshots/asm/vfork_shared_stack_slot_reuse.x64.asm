
vfork_shared_stack_slot_reuse.x64:	file format elf64-x86-64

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

<child_exec>:
               	leal	(%rdi,%rsi), %eax
               	addl	%edx, %eax
               	addl	%ecx, %eax
               	addl	%r8d, %eax
               	addl	%r9d, %eax
               	movl	0x8(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x10(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x18(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x20(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x28(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x30(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x38(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x40(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x48(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x50(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x58(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x60(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x68(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x70(%rsp), %ecx
               	addl	%ecx, %eax
               	andl	$0x7f, %eax
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x110, %rsp            # imm = 0x110
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x1(%rax), %rcx
               	movl	%ecx, (%rdx,%rax,4)
               	movq	%rcx, %rax
               	nop
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %r10d
               	movq	%r10, 0xf8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x1(%rax), %r10d
               	movq	%r10, 0xf0(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x2(%rax), %r10d
               	movq	%r10, 0xe8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x3(%rax), %r10d
               	movq	%r10, 0xe0(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x4(%rax), %r10d
               	movq	%r10, 0xd8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x5(%rax), %r10d
               	movq	%r10, 0xd0(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x6(%rax), %r10d
               	movq	%r10, 0xc8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x7(%rax), %r10d
               	movq	%r10, 0xc0(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x8(%rax), %r10d
               	movq	%r10, 0xb8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0x9(%rax), %r10d
               	movq	%r10, 0xb0(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0xa(%rax), %r10d
               	movq	%r10, 0xa8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,2), %eax
               	leal	0xb(%rax), %r10d
               	movq	%r10, 0xa0(%rsp)
               	callq	<addr>
               	movq	%rax, %rdi
               	testl	%edi, %edi
               	jge	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x2, %eax
               	leave
               	retq
               	testl	%edi, %edi
               	je	<addr>
               	xorl	%edx, %edx
               	movl	%edx, -0x8(%rbp)
               	leaq	-0x8(%rbp), %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	movl	$0x1, %edx
               	movq	%rcx, %r10
               	movq	0xf8(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	incl	%ecx
               	movq	%rax, %rdx
               	orq	$0x2, %rdx
               	movq	%rcx, %r10
               	movq	0xf0(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x2, %ecx
               	movq	%rax, %rdx
               	orq	$0x4, %rdx
               	movq	%rcx, %r10
               	movq	0xe8(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x3, %ecx
               	movq	%rax, %rdx
               	orq	$0x8, %rdx
               	movq	%rcx, %r10
               	movq	0xe0(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x4, %ecx
               	movq	%rax, %rdx
               	orq	$0x10, %rdx
               	movq	%rcx, %r10
               	movq	0xd8(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x5, %ecx
               	movq	%rax, %rdx
               	orq	$0x20, %rdx
               	movq	%rcx, %r10
               	movq	0xd0(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x6, %ecx
               	movq	%rax, %rdx
               	orq	$0x40, %rdx
               	movq	%rcx, %r10
               	movq	0xc8(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x7, %ecx
               	movq	%rax, %rdx
               	orq	$0x80, %rdx
               	movq	%rcx, %r10
               	movq	0xc0(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x8, %ecx
               	movq	%rax, %rdx
               	orq	$0x100, %rdx            # imm = 0x100
               	movq	%rcx, %r10
               	movq	0xb8(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x9, %ecx
               	movq	%rax, %rdx
               	orq	$0x200, %rdx            # imm = 0x200
               	movq	%rcx, %r10
               	movq	0xb0(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0xa, %ecx
               	movq	%rax, %rdx
               	orq	$0x400, %rdx            # imm = 0x400
               	movq	%rcx, %r10
               	movq	0xa8(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmovneq	%rdx, %rax
               	movl	<rip>, %ecx # <addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0xb, %ecx
               	movq	%rax, %rsi
               	orq	$0x800, %rsi            # imm = 0x800
               	movq	%rcx, %r10
               	movq	0xa0(%rsp), %rcx
               	cmpl	%r10d, %ecx
               	cmoveq	%rax, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	leave
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x1(%rax), %r10d
               	movq	%r10, 0x98(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x2(%rax), %r10d
               	movq	%r10, 0x90(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x3(%rax), %r10d
               	movq	%r10, 0x88(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x4(%rax), %r10d
               	movq	%r10, 0x80(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x5(%rax), %r10d
               	movq	%r10, 0x78(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x6(%rax), %r10d
               	movq	%r10, 0x70(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x7(%rax), %r10d
               	movq	%r10, 0x68(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x8(%rax), %r10d
               	movq	%r10, 0x60(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x9(%rax), %r10d
               	movq	%r10, 0x58(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0xa(%rax), %r10d
               	movq	%r10, 0x50(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0xb(%rax), %r10d
               	movq	%r10, 0x48(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0xc(%rax), %r10d
               	movq	%r10, 0x40(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0xd(%rax), %r10d
               	movq	%r10, 0x38(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0xe(%rax), %r10d
               	movq	%r10, 0x30(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0xf(%rax), %r10d
               	movq	%r10, 0x28(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x10(%rax), %r10d
               	movq	%r10, 0x20(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x11(%rax), %r10d
               	movq	%r10, 0x18(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x12(%rax), %r10d
               	movq	%r10, 0x10(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x13(%rax), %r10d
               	movq	%r10, 0x8(%rsp)
               	movl	<rip>, %eax # <addr>
               	leal	(%rax,%rax,4), %eax
               	leal	0x14(%rax), %r10d
               	movq	%r10, (%rsp)
               	callq	<addr>
               	movq	0x98(%rsp), %rax
               	addl	0x90(%rsp), %eax
               	addl	0x88(%rsp), %eax
               	addl	0x80(%rsp), %eax
               	addl	0x78(%rsp), %eax
               	addl	0x70(%rsp), %eax
               	addl	0x68(%rsp), %eax
               	addl	0x60(%rsp), %eax
               	addl	0x58(%rsp), %eax
               	addl	0x50(%rsp), %eax
               	addl	0x48(%rsp), %eax
               	addl	0x40(%rsp), %eax
               	addl	0x38(%rsp), %eax
               	addl	0x30(%rsp), %eax
               	addl	0x28(%rsp), %eax
               	addl	0x20(%rsp), %eax
               	addl	0x18(%rsp), %eax
               	addl	0x10(%rsp), %eax
               	addl	0x8(%rsp), %eax
               	movl	%eax, %edi
               	addl	(%rsp), %edi
               	andl	$0x7f, %edi
               	callq	<addr>
               	ud2
