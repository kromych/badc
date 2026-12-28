
loop_from_a_quotient.x64:	file format elf64-x86-64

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

<from_quotient>:
               	movl	%edx, %eax
               	cltd
               	idivl	%ecx
               	movslq	%eax, %rax
               	movl	$0x28, %ecx
               	cmpl	$0x28, %eax
               	setl	%dl
               	movzbq	%dl, %rdx
               	subq	%rax, %rcx
               	cmpq	$0x10, %rcx
               	setae	%r8b
               	movzbq	%r8b, %r8
               	andq	%r8, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	andq	$-0x8, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x2, %rdx
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	addq	%rdi, %r9
               	leaq	(%r9,%rdx), %r10
               	leaq	(%r8,%rdx), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	addq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%r8,%rcx), %r10
               	vmovups	(%r10), %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm1
               	leaq	(%r9,%rcx), %r10
               	vmovups	%ymm1, (%r10)
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x28, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	incl	%ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	retq

<from_remainder>:
               	movq	%rdx, %r8
               	movl	%r8d, %eax
               	cltd
               	idivl	%ecx
               	movslq	%edx, %rax
               	movl	$0x28, %ecx
               	cmpl	$0x28, %eax
               	setl	%dl
               	movzbq	%dl, %rdx
               	subq	%rax, %rcx
               	cmpq	$0x10, %rcx
               	setae	%r8b
               	movzbq	%r8b, %r8
               	andq	%r8, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	andq	$-0x8, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x2, %rdx
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	addq	%rdi, %r9
               	leaq	(%r9,%rdx), %r10
               	leaq	(%r8,%rdx), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	addq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%r8,%rcx), %r10
               	vmovups	(%r10), %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm1
               	leaq	(%r9,%rcx), %r10
               	vmovups	%ymm1, (%r10)
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x28, %eax
               	jge	<addr>
               	movl	%cs:(%rsi,%rax,4), %ecx
               	incl	%ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	retq

<to_quotient>:
               	movq	%rdx, %r9
               	movq	$-0x28, %r8
               	movl	%r9d, %eax
               	cltd
               	idivl	%ecx
               	cmpl	%eax, %r8d
               	jge	<addr>
               	movl	(%rsi,%r8,4), %eax
               	incl	%eax
               	movl	%eax, (%rdi,%r8,4)
               	incq	%r8
               	movl	%r9d, %eax
               	cltd
               	idivl	%ecx
               	cmpl	%eax, %r8d
               	jl	<addr>
               	retq

<down_from_quotient>:
               	movl	%edx, %eax
               	cltd
               	idivl	%ecx
               	movslq	%eax, %rax
               	cmpl	$-0x28, %eax
               	jl	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	incl	%ecx
               	movl	%ecx, (%rdi,%rax,4)
               	decq	%rax
               	cmpl	$-0x28, %eax
               	jge	<addr>
               	retq

<sum_from_quotient>:
               	movq	%rdx, %rcx
               	xorl	%r8d, %r8d
               	movl	%esi, %eax
               	cltd
               	idivl	%ecx
               	movslq	%eax, %rcx
               	cmpl	$0x14, %ecx
               	jg	<addr>
               	movsbq	%cs:(%rdi,%rcx), %rax
               	addq	%rax, %r8
               	addq	$0x2, %rcx
               	cmpl	$0x14, %ecx
               	jle	<addr>
               	movq	%r8, %rax
               	retq

<main>:
               	pushq	%rax
               	leaq	<rip>, %rax # <addr>
               	leaq	%cs:0x190(%rax), %rsi
               	leaq	<rip>, %rcx # <addr>
               	leaq	%cs:0x190(%rcx), %rdi
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %rdx      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x3e8, %r11d           # imm = 0x3E8
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	vpaddd	%ymm2, %ymm0, %ymm3
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm3, (%rdx)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x400, %rax            # imm = 0x400
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rcx # <addr>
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
               	vpsubb	%ymm1, %ymm0, %ymm2
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm2, (%rdx)
               	vpaddb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	xchgq	%rsi, %rdi
               	movq	$-0xa2, %rdx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movl	$0x1, %ecx
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	jmp	<addr>
               	cmpl	%edi, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %ecx
               	movl	%edx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jge	<addr>
               	movl	(%rsi,%rax,4), %r8d
               	cmpl	$0x44, %eax
               	jl	<addr>
               	nop
               	cmpl	$0x8b, %eax
               	jg	<addr>
               	movl	(%r9,%rax,4), %edi
               	incl	%edi
               	jmp	<addr>
               	movq	%rdx, %rdi
               	jmp	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movl	$0xa2, %edx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movl	$0x1, %ecx
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	jmp	<addr>
               	cmpl	%edi, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %ecx
               	movl	%edx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jge	<addr>
               	movl	(%rsi,%rax,4), %r8d
               	cmpl	$0x84, %eax
               	jl	<addr>
               	cmpl	$0x8b, %eax
               	jg	<addr>
               	movl	(%r9,%rax,4), %edi
               	incl	%edi
               	jmp	<addr>
               	movq	%rdx, %rdi
               	jmp	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movq	$-0xa2, %rdx
               	movl	$0x32, %ecx
               	callq	<addr>
               	movl	$0x1, %ecx
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	jmp	<addr>
               	cmpl	%edi, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %ecx
               	movl	%edx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jge	<addr>
               	movl	(%rsi,%rax,4), %r8d
               	cmpl	$0x58, %eax
               	jl	<addr>
               	cmpl	$0x8b, %eax
               	jg	<addr>
               	movl	(%r9,%rax,4), %edi
               	incl	%edi
               	jmp	<addr>
               	movq	%rdx, %rdi
               	jmp	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movq	$-0xa2, %rdx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movl	$0x1, %ecx
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	jmp	<addr>
               	cmpl	%edi, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %ecx
               	movl	%edx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jge	<addr>
               	movl	(%rsi,%rax,4), %r8d
               	cmpl	$0x3c, %eax
               	jl	<addr>
               	nop
               	cmpl	$0x43, %eax
               	jg	<addr>
               	movl	(%r9,%rax,4), %edi
               	incl	%edi
               	jmp	<addr>
               	movq	%rdx, %rdi
               	jmp	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movq	$-0xa2, %rdx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movl	$0x1, %ecx
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	jmp	<addr>
               	cmpl	%edi, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %ecx
               	movl	%edx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jge	<addr>
               	movl	(%rsi,%rax,4), %r8d
               	cmpl	$0x3c, %eax
               	jl	<addr>
               	cmpl	$0x44, %eax
               	jg	<addr>
               	movl	(%r9,%rax,4), %edi
               	incl	%edi
               	jmp	<addr>
               	movq	%rdx, %rdi
               	jmp	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x20(%rax), %rdi
               	movq	$-0x64, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	cmpq	$0x50, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
