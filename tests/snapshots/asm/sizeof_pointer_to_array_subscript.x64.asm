
sizeof_pointer_to_array_subscript.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movl	$0x3e903e8, <rip> # imm = 0x3E903E8
                                                # <addr>
               	movl	$0x3eb03ea, <rip> # imm = 0x3EB03EA
                                                # <addr>
               	movl	$0x3ed03ec, <rip> # imm = 0x3ED03EC
                                                # <addr>
               	movl	$0x3ef03ee, <rip> # imm = 0x3EF03EE
                                                # <addr>
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x300000002, %rax      # imm = 0x300000002
               	movl	$0x3, %ebx
               	movq	%rax, <rip> # <addr>
               	movl	$0x4, %r11d
               	movabsq	$0x6400000004, %rax     # imm = 0x6400000004
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x6600000065, %rax     # imm = 0x6600000065
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x6800000067, %rax     # imm = 0x6800000067
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xc9000000c8, %rax     # imm = 0xC9000000C8
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xcb000000ca, %rax     # imm = 0xCB000000CA
               	movq	%rax, <rip> # <addr>
               	movl	$0xcc, <rip> # <addr>
               	xorl	%eax, %eax
               	xorl	%r10d, %r10d
               	imulq	$0x14, %rax, %rcx
               	addq	%rsi, %rcx
               	movl	(%rcx), %edi
               	imull	$0x64, %eax, %edx
               	cmpl	%edx, %edi
               	jne	<addr>
               	movl	$0x1, %r10d
               	movl	0x4(%rcx), %edi
               	leal	0x1(%rdx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x2, %r10d
               	movl	0x8(%rcx), %edi
               	leal	0x2(%rdx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x3, %r10d
               	movl	0xc(%rcx), %edi
               	leal	0x3(%rdx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	0x10(%rcx), %ecx
               	addl	$0x4, %edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	xorl	%r10d, %r10d
               	imulq	$0x14, %rax, %rcx
               	addq	%rsi, %rcx
               	movl	(%rcx), %edi
               	imull	$0x64, %eax, %edx
               	cmpl	%edx, %edi
               	jne	<addr>
               	movl	$0x1, %r10d
               	movl	0x4(%rcx), %edi
               	leal	0x1(%rdx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x2, %r10d
               	movl	0x8(%rcx), %edi
               	leal	0x2(%rdx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	0xc(%rcx), %edi
               	leal	0x3(%rdx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	0x10(%rcx), %ecx
               	addl	$0x4, %edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	movw	$0x100, <rip> # imm = 0x100
                                                # <addr>
               	movw	$0x302, <rip> # imm = 0x302
                                                # <addr>
               	movw	$0x504, <rip> # imm = 0x504
                                                # <addr>
               	movw	$0x706, <rip> # imm = 0x706
                                                # <addr>
               	movw	$0x908, <rip> # imm = 0x908
                                                # <addr>
               	movw	$0xb0a, <rip> # imm = 0xB0A
                                                # <addr>
               	movw	$0xd0c, <rip> # imm = 0xD0C
                                                # <addr>
               	movw	$0xf0e, <rip> # imm = 0xF0E
                                                # <addr>
               	movw	$0x1110, <rip> # imm = 0x1110
                                                # <addr>
               	movw	$0x1312, <rip> # imm = 0x1312
                                                # <addr>
               	movw	$0x1514, <rip> # imm = 0x1514
                                                # <addr>
               	movw	$0x1716, <rip> # imm = 0x1716
                                                # <addr>
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	imulq	$0xc, %rdx, %rax
               	movsbq	(%r9,%rax), %rcx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movl	$0x1, %r10d
               	leaq	(%r9,%rax), %rcx
               	movsbq	0x1(%rcx), %rdi
               	leal	0x1(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x2, %r10d
               	movsbq	%cs:0x2(%rcx), %rdi
               	leal	%cs:0x2(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x3, %ebx
               	movsbq	%cs:0x3(%rcx), %rdi
               	leal	%cs:0x3(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x1, %r11d
               	movsbq	%cs:0x4(%rcx), %rdi
               	leal	%cs:0x4(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x1, %r10d
               	movsbq	%cs:0x5(%rcx), %rdi
               	leal	%cs:0x5(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x2, %r10d
               	movsbq	%cs:0x6(%rcx), %rdi
               	leal	%cs:0x6(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movsbq	0x7(%rcx), %rdi
               	leal	0x7(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x2, %r11d
               	movsbq	0x8(%rcx), %rdi
               	leal	0x8(%rax), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	$0x1, %r10d
               	movsbq	0x9(%rcx), %rsi
               	leal	0x9(%rax), %edi
               	cmpl	%edi, %esi
               	jne	<addr>
               	movsbq	0xa(%rcx), %rsi
               	leal	0xa(%rax), %edi
               	cmpl	%edi, %esi
               	jne	<addr>
               	movsbq	0xb(%rcx), %rcx
               	addl	$0xb, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	incq	%rdx
               	cmpl	$0x2, %edx
               	jl	<addr>
               	xorl	%edx, %edx
               	xorl	%edi, %edi
               	imulq	$0xc, %rdx, %rcx
               	movsbq	(%r9,%rcx), %rax
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	$0x1, %r8d
               	leaq	(%r9,%rcx), %rax
               	movsbq	0x1(%rax), %rsi
               	leal	0x1(%rcx), %r10d
               	cmpl	%r10d, %esi
               	jne	<addr>
               	movl	$0x2, %r11d
               	movsbq	%cs:0x2(%rax), %rsi
               	leal	%cs:0x2(%rcx), %r10d
               	cmpl	%r10d, %esi
               	jne	<addr>
               	movl	$0x3, %r11d
               	movsbq	%cs:0x3(%rax), %rsi
               	leal	%cs:0x3(%rcx), %r10d
               	cmpl	%r10d, %esi
               	jne	<addr>
               	movsbq	0x4(%rax), %r10
               	leal	0x4(%rcx), %esi
               	cmpl	%esi, %r10d
               	jne	<addr>
               	movl	$0x1, %ebx
               	movsbq	0x5(%rax), %r10
               	leal	0x1(%rsi), %r11d
               	cmpl	%r11d, %r10d
               	jne	<addr>
               	movl	$0x2, %ebx
               	movsbq	0x6(%rax), %r10
               	leal	0x2(%rsi), %r11d
               	cmpl	%r11d, %r10d
               	jne	<addr>
               	movl	$0x3, %r11d
               	movsbq	%cs:0x7(%rax), %r10
               	addl	$0x3, %esi
               	cmpl	%esi, %r10d
               	jne	<addr>
               	movl	$0x2, %esi
               	movsbq	0x8(%rax), %r8
               	addl	$0x8, %ecx
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	movl	$0x1, %r8d
               	movsbq	0x9(%rax), %rdi
               	leal	0x1(%rcx), %r10d
               	cmpl	%r10d, %edi
               	jne	<addr>
               	movsbq	%cs:0xa(%rax), %rdi
               	leal	%cs:0x2(%rcx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movsbq	0xb(%rax), %rax
               	addl	$0x3, %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	incq	%rdx
               	cmpl	$0x2, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	movq	%rsi, %rdi
               	movq	%r11, %r8
               	imull	$0xc, %edx, %eax
               	addl	$0x6e, %eax
               	shll	$0x2, %edi
               	addl	%edi, %eax
               	addl	%r8d, %eax
               	popq	%rbx
               	retq
               	movq	%rsi, %rdi
               	movq	%rsi, %r8
               	jmp	<addr>
               	movq	%rsi, %rdi
               	jmp	<addr>
               	movq	%rdi, %r8
               	movq	%rsi, %rdi
               	jmp	<addr>
               	movq	%r8, %rdi
               	movq	%r11, %r8
               	jmp	<addr>
               	movq	%r8, %rdi
               	movq	%rbx, %r8
               	jmp	<addr>
               	movq	%r8, %rdi
               	movq	%rbx, %r8
               	jmp	<addr>
               	xchgq	%r8, %rdi
               	jmp	<addr>
               	movq	%r11, %r8
               	jmp	<addr>
               	movq	%r11, %r8
               	jmp	<addr>
               	movq	%rdi, %r8
               	jmp	<addr>
               	movq	%r11, %rsi
               	movq	%rbx, %r10
               	imull	$0xc, %edx, %eax
               	addl	$0x50, %eax
               	shll	$0x2, %esi
               	addl	%esi, %eax
               	addl	%r10d, %eax
               	popq	%rbx
               	retq
               	movq	%r11, %rsi
               	movq	%r11, %r10
               	jmp	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movq	%rsi, %r10
               	movq	%r11, %rsi
               	jmp	<addr>
               	movq	%r11, %rsi
               	movq	%rbx, %r10
               	jmp	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movq	%rsi, %r10
               	movq	%r11, %rsi
               	jmp	<addr>
               	movq	%rbx, %r10
               	jmp	<addr>
               	movq	%rsi, %r10
               	jmp	<addr>
               	movq	%r11, %r10
               	leal	(%rax,%rax,4), %eax
               	addl	$0x3c, %eax
               	addl	%r10d, %eax
               	popq	%rbx
               	retq
               	movq	%rbx, %r10
               	jmp	<addr>
               	movq	%r11, %r10
               	leal	(%rax,%rax,4), %eax
               	addl	$0x28, %eax
               	addl	%r10d, %eax
               	popq	%rbx
               	retq
