
scope_exit_storage.x64:	file format elf64-x86-64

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

<fill>:
               	movl	$0x200, %ecx            # imm = 0x200
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %ymm1
               	imull	$0x1f, %esi, %edx
               	vmovd	%edx, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	vpcmpeqd	%ymm3, %ymm3, %ymm3
               	vpaddb	%ymm0, %ymm2, %ymm4
               	vpand	%ymm3, %ymm4, %ymm4
               	leaq	(%rdi,%rax), %rdx
               	vmovups	%ymm4, (%rdx)
               	vpaddb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	movl	%esi, 0x200(%rdi)
               	movl	%esi, %eax
               	notl	%eax
               	movl	%eax, 0x204(%rdi)
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	retq

<intact>:
               	xorl	%eax, %eax
               	imull	$0x1f, %esi, %edx
               	movzbq	(%rdi,%rax), %r8
               	leal	(%rdx,%rax), %ecx
               	andl	$0xff, %ecx
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movl	0x200(%rdi), %eax
               	cmpl	%esi, %eax
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	0x204(%rdi), %eax
               	notl	%esi
               	cmpl	%esi, %eax
               	sete	%al
               	movzbq	%al, %rax
               	retq
               	xorl	%eax, %eax
               	retq

<release>:
               	pushq	%rax
               	movq	(%rdi), %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	0x200(%rdi), %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	popq	%r11
               	retq

<crc_shape>:
               	subq	$0x238, %rsp            # imm = 0x238
               	testl	%edi, %edi
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	movq	%rdi, 0x220(%rsp)
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	$0x7, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	testl	%eax, %eax
               	movq	%rdx, %r10
               	cmovneq	%rcx, %r10
               	movq	%r10, 0x218(%rsp)
               	leaq	0x220(%rsp), %rdi
               	callq	<addr>
               	movq	0x218(%rsp), %rax
               	addq	$0x238, %rsp            # imm = 0x238
               	retq
               	leaq	0x220(%rsp), %rdi
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	addq	$0x238, %rsp            # imm = 0x238
               	retq
               	cmpl	$0x1, %edi
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	movq	%rdi, 0x228(%rsp)
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	$0x8, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x2, %edx
               	testl	%eax, %eax
               	movq	%rdx, %r10
               	cmovneq	%rcx, %r10
               	movq	%r10, 0x218(%rsp)
               	leaq	0x228(%rsp), %rdi
               	callq	<addr>
               	movq	0x218(%rsp), %rax
               	addq	$0x238, %rsp            # imm = 0x238
               	retq
               	leaq	0x228(%rsp), %rdi
               	callq	<addr>
               	jmp	<addr>

<loop_exits>:
               	subq	$0x428, %rsp            # imm = 0x428
               	pushq	%r12
               	pushq	%rbx
               	leaq	0x10(%rsp), %rdi
               	movl	$0x64, %esi
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	incl	%ebx
               	nop
               	cmpl	$0x6, %ebx
               	jge	<addr>
               	leal	0x65(%rbx), %r12d
               	movq	%r12, %rsi
               	leaq	0x220(%rsp), %rdi
               	callq	<addr>
               	movq	%r12, %rsi
               	leaq	0x220(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x1, %ebx
               	je	<addr>
               	cmpl	$0x3, %ebx
               	jne	<addr>
               	leaq	0x220(%rsp), %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	leaq	0x220(%rsp), %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0x64, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0xc, %edx
               	testl	%eax, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x428, %rsp            # imm = 0x428
               	retq

<goto_exits>:
               	subq	$0x438, %rsp            # imm = 0x438
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, 0x438(%rsp)
               	leaq	0x10(%rsp), %rdi
               	movl	$0x82, %esi
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	incl	%ebx
               	cmpl	$0x3, %ebx
               	jge	<addr>
               	leal	0x83(%rbx), %r12d
               	movq	%r12, %rsi
               	leaq	0x220(%rsp), %rdi
               	nop
               	callq	<addr>
               	movq	%r12, %rsi
               	leaq	0x220(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x14, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	cmpl	$0x0, 0x438(%rsp)
               	je	<addr>
               	leaq	0x220(%rsp), %rdi
               	movl	$0x8c, %esi
               	callq	<addr>
               	leaq	0x220(%rsp), %rdi
               	movl	$0x8c, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x16, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0x82, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x17, %edx
               	testl	%eax, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	leaq	0x220(%rsp), %rdi
               	movl	$0x85, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x15, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x438, %rsp            # imm = 0x438
               	retq

<switch_exits>:
               	subq	$0x430, %rsp            # imm = 0x430
               	pushq	%rbx
               	movq	%rdi, %rbx
               	leaq	0x10(%rsp), %rdi
               	movl	$0x96, %esi
               	callq	<addr>
               	cmpl	$0x1, %ebx
               	jl	<addr>
               	cmpl	$0x1, %ebx
               	je	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x96, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x20, %edx
               	testl	%eax, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	addq	$0x430, %rsp            # imm = 0x430
               	retq
               	leaq	0x220(%rsp), %rdi
               	movl	$0x98, %esi
               	callq	<addr>
               	leaq	0x220(%rsp), %rdi
               	movl	$0x98, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1f, %eax
               	popq	%rbx
               	addq	$0x430, %rsp            # imm = 0x430
               	retq
               	leaq	0x220(%rsp), %rdi
               	movl	$0x97, %esi
               	callq	<addr>
               	leaq	0x220(%rsp), %rdi
               	movl	$0x97, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1e, %eax
               	popq	%rbx
               	addq	$0x430, %rsp            # imm = 0x430
               	retq

<vla_exits>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	movl	$0x800, %edx            # imm = 0x800
               	movl	$0x2000, %esi           # imm = 0x2000
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	incl	%ecx
               	nopl	(%rax,%rax)
               	cmpl	%esi, %ecx
               	jge	<addr>
               	movq	%rsp, %rdi
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r8
               	subq	%r11, %r8
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	nopl	(%rax,%rax)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r8, %rsp
               	movb	%cl, (%r8)
               	movsbq	%cl, %r8
               	movl	%r8d, <rip> # <addr>
               	nopl	(%rax,%rax)
               	testb	$0x1, %cl
               	je	<addr>
               	movq	%rdi, %rsp
               	jmp	<addr>
               	incl	%eax
               	movq	%rdi, %rsp
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	movq	%rsp, %rdi
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r8
               	subq	%r11, %r8
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r8, %rsp
               	movb	%cl, 0x7ff(%r8)
               	movsbq	%cl, %r8
               	movl	%r8d, <rip> # <addr>
               	incl	%eax
               	movq	%rdi, %rsp
               	incl	%ecx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incl	%ecx
               	nopl	(%rax)
               	cmpl	%esi, %ecx
               	jge	<addr>
               	movq	%rsp, %rdi
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r8
               	subq	%r11, %r8
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	nopl	(%rax,%rax)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r8, %rsp
               	movb	%cl, (%r8)
               	movsbq	%cl, %r8
               	movl	%r8d, <rip> # <addr>
               	nopl	(%rax,%rax)
               	testb	$0x1, %cl
               	je	<addr>
               	movq	%rdi, %rsp
               	jmp	<addr>
               	incl	%eax
               	movq	%rdi, %rsp
               	jmp	<addr>
               	leave
               	retq

<touch>:
               	subq	$0x48, %rsp
               	movsbq	%dil, %rcx
               	movb	%dil, (%rsp)
               	movsbq	(%rsp), %rax
               	subl	%ecx, %eax
               	addq	$0x48, %rsp
               	retq

<vla_entered_by_goto>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	$0x800, %r12d           # imm = 0x800
               	xorl	%ebx, %ebx
               	movq	%rbx, %rax
               	jmp	<addr>
               	leal	0x2(%rax), %r13d
               	movq	%rsp, %rax
               	movq	%r12, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	nopl	(%rax)
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	nopl	(%rax,%rax)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	movb	$0x5, (%rcx)
               	movl	$0x5, <rip> # <addr>
               	movq	%rax, %rsp
               	movq	%rbx, %rdi
               	callq	<addr>
               	addl	%r13d, %eax
               	incl	%ebx
               	cmpl	$0x3e8, %ebx            # imm = 0x3E8
               	jge	<addr>
               	testl	%ebx, %ebx
               	je	<addr>
               	nopw	(%rax,%rax)
               	testb	$0x1, %bl
               	jne	<addr>
               	incl	%eax
               	jmp	<addr>
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	leave
               	retq

<main>:
               	pushq	%rax
               	xorl	%edi, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x2, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0x6, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%r11
               	retq
               	xorl	%edi, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x2, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x800, %edi            # imm = 0x800
               	movl	$0x2000, %esi           # imm = 0x2000
               	callq	<addr>
               	cmpl	$0x4000, %eax           # imm = 0x4000
               	je	<addr>
               	movl	$0x28, %eax
               	popq	%r11
               	retq
               	movl	$0x800, %edi            # imm = 0x800
               	movl	$0x3e8, %esi            # imm = 0x3E8
               	callq	<addr>
               	cmpl	$0x9c3, %eax            # imm = 0x9C3
               	je	<addr>
               	movl	$0x29, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
