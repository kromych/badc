
avx_halves_and_casts.x64:	file format elf64-x86-64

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

<half>:
               	subq	$0x28, %rsp
               	testl	%edi, %edi
               	je	<addr>
               	leaq	(%rsp), %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vmovups	%xmm0, (%rsp)
               	vmovups	(%rax), %xmm0
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rax
               	vzeroupper
               	vmovups	%xmm0, 0x10(%rsp)
               	jmp	<addr>

<put>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	testl	%edi, %edi
               	je	<addr>
               	leaq	(%rsp), %rax
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	vmovups	(%rax), %ymm0
               	leave
               	retq
               	leaq	0x20(%rsp), %rax
               	vinserti128	$0x0, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>

<sum>:
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpunpckhqdq	%xmm0, %xmm0, %xmm1 # xmm1 = xmm0[1,1]
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpshufd	$0xb1, %xmm0, %xmm1     # xmm1 = xmm0[1,0,3,2]
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vzeroupper
               	retq

<main>:
               	subq	$0xc8, %rsp
               	vmovq	<rip>, %xmm0
               	movq	$-0x2dc6bd, %rcx        # imm = 0xFFD23943
               	vpinsrd	$0x1, %ecx, %xmm0, %xmm0
               	movq	$-0x1e847a, %rcx        # imm = 0xFFE17B86
               	vmovaps	%xmm0, %xmm1
               	vpinsrd	$0x2, %ecx, %xmm1, %xmm1
               	movq	$-0xf4237, %rcx         # imm = 0xFFF0BDC9
               	vmovaps	%xmm1, %xmm2
               	vpinsrd	$0x3, %ecx, %xmm2, %xmm2
               	vmovdqa	%xmm2, %xmm1
               	vmovq	<rip>, %xmm3
               	movl	$0xf424f, %eax          # imm = 0xF424F
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	movl	$0x1e8492, %eax         # imm = 0x1E8492
               	vmovaps	%xmm3, %xmm4
               	vpinsrd	$0x2, %eax, %xmm4, %xmm4
               	movl	$0x2dc6d5, %eax         # imm = 0x2DC6D5
               	vpinsrd	$0x3, %eax, %xmm4, %xmm4
               	vinserti128	$0x1, %xmm4, %ymm1, %ymm1
               	movq	$-0x1, %rax
               	vmovd	%eax, %xmm5
               	movq	$-0x8, %rax
               	vpinsrd	$0x1, %eax, %xmm5, %xmm5
               	movq	$-0xf, %rax
               	vmovaps	%xmm5, %xmm6
               	vpinsrd	$0x2, %eax, %xmm6, %xmm6
               	movq	$-0x16, %rax
               	vmovaps	%xmm6, %xmm14
               	vpinsrd	$0x3, %eax, %xmm14, %xmm14
               	vmovups	%xmm14, 0x70(%rsp)
               	vmovups	%xmm0, 0x60(%rsp)
               	vmovups	%xmm2, 0x50(%rsp)
               	vmovups	%xmm3, 0x30(%rsp)
               	vmovups	%xmm4, 0x20(%rsp)
               	vmovups	%xmm5, 0x40(%rsp)
               	vmovups	%ymm1, (%rsp)
               	vmovaps	%ymm1, %ymm0
               	xorl	%edi, %edi
               	callq	<addr>
               	vmovups	(%rsp), %ymm1
               	vmovups	%xmm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x60(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vmovups	0x50(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovups	%ymm1, (%rsp)
               	vmovaps	%ymm1, %ymm0
               	movl	$0x1, %edi
               	callq	<addr>
               	vmovups	(%rsp), %ymm1
               	vmovups	%xmm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x30(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vmovups	0x20(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x2, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovdqa	%xmm1, %xmm0
               	vmovups	%xmm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x60(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vmovups	0x50(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x3, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovups	%ymm1, (%rsp)
               	vmovaps	%ymm1, %ymm0
               	vmovups	0x70(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	vmovups	(%rsp), %ymm1
               	vmovups	%ymm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x40(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vmovups	0x70(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovq	%xmm15, %rax
               	vmovups	0x30(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrq	$0x1, %xmm15, %rcx
               	vmovups	0x20(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x4, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovups	%ymm1, (%rsp)
               	vmovaps	%ymm1, %ymm0
               	vmovups	0x70(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	vmovups	(%rsp), %ymm1
               	vmovups	%ymm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x60(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vmovups	0x50(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovq	%xmm15, %rax
               	vmovups	0x40(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrq	$0x1, %xmm15, %rcx
               	vmovups	0x70(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x5, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovups	0x70(%rsp), %xmm2
               	vmovdqa	%xmm2, %xmm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x40(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovq	%xmm15, %rax
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrq	$0x1, %xmm15, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x6, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovdqa	%xmm1, %xmm0
               	vmovdqa	%xmm0, %xmm0
               	vmovups	0x70(%rsp), %xmm2
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x60(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vmovups	0x50(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovq	%xmm15, %rax
               	vmovups	0x40(%rsp), %xmm14
               	vmovq	%xmm14, %rcx
               	xorq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrq	$0x1, %xmm15, %rcx
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x7, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovups	0x70(%rsp), %xmm2
               	vmovdqa	%xmm2, %xmm0
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovups	0x40(%rsp), %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovq	%xmm15, %rax
               	vmovq	%xmm3, %rcx
               	xorq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrq	$0x1, %xmm15, %rcx
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x8, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovaps	%ymm1, %ymm0
               	callq	<addr>
               	vzeroupper
               	cmpl	$0xffc2f754, %eax       # imm = 0xFFC2F754
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovss	<rip>, %xmm4
               	vmovq	<rip>, %xmm0
               	movl	$0xbf400000, %eax       # imm = 0xBF400000
               	vmovaps	%xmm0, %xmm5
               	vpinsrd	$0x1, %eax, %xmm5, %xmm5
               	movl	$0xbe800000, %ecx       # imm = 0xBE800000
               	vmovaps	%xmm5, %xmm0
               	vpinsrd	$0x2, %ecx, %xmm0, %xmm0
               	movl	$0x3e800000, %edx       # imm = 0x3E800000
               	vmovaps	%xmm0, %xmm6
               	vpinsrd	$0x3, %edx, %xmm6, %xmm6
               	vmovdqa	%xmm6, %xmm0
               	vmovss	<rip>, %xmm7
               	vmovq	<rip>, %xmm1
               	movl	$0x3fa00000, %esi       # imm = 0x3FA00000
               	vmovaps	%xmm1, %xmm2
               	vpinsrd	$0x1, %esi, %xmm2, %xmm2
               	movl	$0x3fe00000, %edi       # imm = 0x3FE00000
               	vmovaps	%xmm2, %xmm1
               	vpinsrd	$0x2, %edi, %xmm1, %xmm1
               	movl	$0x40100000, %r8d       # imm = 0x40100000
               	vmovaps	%xmm1, %xmm3
               	vpinsrd	$0x3, %r8d, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm0, %ymm0
               	movl	$0x42c80000, %r9d       # imm = 0x42C80000
               	vmovd	%r9d, %xmm1
               	movl	$0x42ca0000, %r9d       # imm = 0x42CA0000
               	vmovaps	%xmm1, %xmm8
               	vpinsrd	$0x1, %r9d, %xmm8, %xmm8
               	movl	$0x42cc0000, %r9d       # imm = 0x42CC0000
               	vmovaps	%xmm8, %xmm1
               	vpinsrd	$0x2, %r9d, %xmm1, %xmm1
               	movl	$0x42ce0000, %r9d       # imm = 0x42CE0000
               	vmovaps	%xmm1, %xmm9
               	vpinsrd	$0x3, %r9d, %xmm9, %xmm9
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovups	%xmm1, 0xa0(%rsp)
               	vmovq	%xmm1, %r9
               	vmovq	%xmm2, %r10
               	xorq	%r10, %r9
               	vpextrq	$0x1, %xmm1, %r10
               	vpextrq	$0x1, %xmm3, %r11
               	xorq	%r11, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	vzeroupper
               	movl	$0xa, %eax
               	addq	$0xc8, %rsp
               	retq
               	vinserti128	$0x0, %xmm9, %ymm0, %ymm1
               	vmovups	%ymm1, 0xa0(%rsp)
               	vmovq	%xmm1, %r9
               	vmovq	%xmm8, %r10
               	xorq	%r10, %r9
               	vpextrq	$0x1, %xmm1, %r10
               	vpextrq	$0x1, %xmm9, %r11
               	xorq	%r11, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	jne	<addr>
               	vextracti128	$0x1, %ymm1, %xmm15
               	vmovq	%xmm15, %r9
               	vmovq	%xmm2, %r10
               	xorq	%r10, %r9
               	vextracti128	$0x1, %ymm1, %xmm15
               	vpextrq	$0x1, %xmm15, %r10
               	vpextrq	$0x1, %xmm3, %r11
               	xorq	%r11, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	vzeroupper
               	movl	$0xb, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovdqa	%xmm0, %xmm1
               	vmovdqa	%xmm0, %xmm2
               	vaddps	%xmm2, %xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vaddps	%xmm3, %xmm2, %xmm2
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0xa0(%rsp)
               	vmovaps	%xmm1, %xmm2
               	vmovaps	%xmm4, %xmm3
               	vaddss	%xmm4, %xmm3, %xmm3
               	vucomiss	%xmm3, %xmm2
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0xc, %eax
               	addq	$0xc8, %rsp
               	retq
               	vpermilps	$0x1, %xmm1, %xmm2 # xmm2 = xmm1[1,0,0,0]
               	vmovq	%rax, %xmm3
               	vmovq	%rax, %xmm4
               	vaddss	%xmm4, %xmm3, %xmm3
               	vucomiss	%xmm3, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x2, %xmm1, %xmm1 # xmm1 = xmm1[2,0,0,0]
               	vmovq	%rcx, %xmm2
               	vmovq	%rcx, %xmm3
               	vaddss	%xmm3, %xmm2, %xmm2
               	vucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	0xac(%rsp), %xmm1
               	vmovq	%rdx, %xmm2
               	vmovq	%rdx, %xmm3
               	vaddss	%xmm3, %xmm2, %xmm2
               	vucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	0xb0(%rsp), %xmm1
               	vmovaps	%xmm7, %xmm2
               	vmovaps	%xmm7, %xmm3
               	vaddss	%xmm3, %xmm2, %xmm2
               	vucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	0xb4(%rsp), %xmm1
               	vmovq	%rsi, %xmm2
               	vmovq	%rsi, %xmm3
               	vaddss	%xmm3, %xmm2, %xmm2
               	vucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	0xb8(%rsp), %xmm1
               	vmovq	%rdi, %xmm2
               	vmovq	%rdi, %xmm3
               	vaddss	%xmm3, %xmm2, %xmm2
               	vucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	0xbc(%rsp), %xmm1
               	vmovq	%r8, %xmm2
               	vmovq	%r8, %xmm3
               	vaddss	%xmm3, %xmm2, %xmm2
               	vucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0xa0(%rsp)
               	vmovq	%xmm0, %rax
               	vmovq	%xmm5, %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vpextrq	$0x1, %xmm6, %rdx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0xc8, %rsp
               	retq
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm1
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovups	%xmm0, 0x80(%rsp)
               	vmovapd	%xmm0, %xmm2
               	vucomisd	<rip>, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0xe, %eax
               	addq	$0xc8, %rsp
               	retq
               	vmovdqa	%xmm1, %xmm0
               	vmovdqa	%xmm0, %xmm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vmovapd	%xmm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0]
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovapd	%xmm15, %xmm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm15
               	vucomisd	%xmm15, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpermilpd	$0x1, %xmm15, %xmm0 # xmm0 = xmm15[1,0]
               	vzeroupper
               	vmovq	%rax, %xmm15
               	vucomisd	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0xf, %eax
               	addq	$0xc8, %rsp
               	retq
               	addq	$0xc8, %rsp
               	retq
