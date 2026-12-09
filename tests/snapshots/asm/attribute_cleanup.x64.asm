
attribute_cleanup.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x1, <rip> # <addr>
               	movl	$0x3, (%rcx,%rax,4)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0x2, (%rcx,%rax,4)
               	movl	$0x1, %eax
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	retq
               	movl	$0x0, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %ecx
               	movl	%ecx, <rip> # <addr>
               	movl	$0x2bc, (%rdx,%rax,4)   # imm = 0x2BC
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpl	$0x2bc, <rip> # imm = 0x2BC
                                                # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movl	$0x0, <rip> # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	incl	%eax
               	cmpl	$0x3, %eax
               	jge	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	je	<addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	jmp	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rdx,%rcx,4)
               	leaq	<rip>, %rcx # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0x32, (%rcx,%rax,4)
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x32, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	xorl	%ecx, %ecx
               	movl	$0x1, <rip> # <addr>
               	movl	$0xc, (%rax,%rcx,4)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0xb, (%rax,%rcx,4)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0xa, (%rax,%rcx,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	xorl	%ecx, %ecx
               	movl	$0x1, <rip> # <addr>
               	movl	$0xc, (%rax,%rcx,4)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0xb, (%rax,%rcx,4)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0xa, (%rax,%rcx,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	xorl	%ecx, %ecx
               	movl	$0x1, <rip> # <addr>
               	movl	$0x29, (%rax,%rcx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x28, (%rax,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x29, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x28, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x29, (%rax,%rcx,4)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0x28, (%rax,%rcx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x29, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x28, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	xorl	%ecx, %ecx
               	movl	$0x1, <rip> # <addr>
               	movl	$0x15, (%rax,%rcx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x14, (%rax,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x15, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	movl	%ecx, <rip> # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0x15, (%rax,%rcx,4)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0x14, (%rax,%rcx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x15, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	xorl	%eax, %eax
               	retq
